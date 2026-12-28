use crate::app_log::{AppLog, AppPaths, wall_clock_ms};
use crate::backend::{BackendEvent, BackendHandle};
use crate::desktop_info::{current_diagnostics, launch_project_link};
use crate::painter::Direct2DPainter;
use crate::platform;
use crate::preview::{NativePreview, clear_thumbnails, load_thumbnails};
use crate::tray::{ShellEvent, ShellQueue, TrayController};
use crate::updater::{UpdaterEvent, UpdaterQueue, manifest_file_name, spawn_check, spawn_install};
use crate::window_state::persist_window_placement;
use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, NodeId as A11yNodeId, TreeUpdate,
};
use accesskit_windows::Adapter;
use obsbot4windows_gui_bridge::BridgeEvent;
use obsbot4windows_gui_core::a11y::{build_tree, build_tree_update, resolve_node_hit};
use obsbot4windows_gui_core::host::Host;
use obsbot4windows_gui_core::layout::Layout;
use obsbot4windows_gui_core::model::{Effect, RectF, State, UiCommand};
use obsbot4windows_gui_core::panels::PanelKind;
use obsbot4windows_gui_core::preview::PreviewState;
use obsbot4windows_gui_core::shell::{CloseLifecycle, CloseStep, tray_state};
use obsbot4windows_gui_core::theme::Palette;
use obsbot4windows_gui_core::view::View;
use obsbot4windows_gui_core::views::draw_views;
use serde_json::json;
use std::path::PathBuf;
use std::ptr;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D_SIZE_U, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget;
use windows::Win32::Graphics::DirectWrite::IDWriteFactory;
use windows::Win32::Graphics::Gdi::{HDC, InvalidateRect};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, MB_ICONINFORMATION, MB_OK, MessageBoxW, PostMessageW, SW_HIDE, SW_RESTORE,
    SW_SHOW, SetForegroundWindow, ShowWindow,
};
use windows::core::w;

pub struct AppGraphics {
    pub hwnd: HWND,
    pub target: ID2D1HwndRenderTarget,
    pub dwrite: IDWriteFactory,
}

pub struct AppConfig {
    pub dark: bool,
    pub high_contrast: bool,
    pub preview_enabled: bool,
    pub endpoint: PathBuf,
    pub fake: Option<Vec<String>>,
    pub paths: AppPaths,
    pub log: AppLog,
}

struct A11yActions {
    queue: Arc<Mutex<Vec<(A11yNodeId, Action)>>>,
    raw_hwnd: isize,
}

impl ActionHandler for A11yActions {
    fn do_action(&mut self, request: ActionRequest) {
        self.queue
            .lock()
            .unwrap()
            .push((request.target_node, request.action));
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.raw_hwnd as *mut std::ffi::c_void)),
                platform::A11Y_MESSAGE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

struct TreeProvider<'a> {
    state: &'a State,
}

impl ActivationHandler for TreeProvider<'_> {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(build_tree(self.state))
    }
}

pub struct NativeApp {
    hwnd: HWND,
    a11y: Option<Adapter>,
    a11y_queue: Arc<Mutex<Vec<(A11yNodeId, Action)>>>,
    pub(crate) edit: crate::ime::EditChrome,
    editing_sync: bool,
    target: ID2D1HwndRenderTarget,
    dwrite: IDWriteFactory,
    state: State,
    preview: NativePreview,
    preview_device_block: Option<PreviewState>,
    endpoint: PathBuf,
    fake: Option<Vec<String>>,
    backend_shared: Arc<Mutex<Vec<BackendEvent>>>,
    backend: Option<BackendHandle>,
    paths: AppPaths,
    log: AppLog,
    lifecycle: CloseLifecycle,
    tray: Option<TrayController>,
    tray_events: Option<ShellQueue>,
    tray_commands: Vec<UiCommand>,
    updater_events: UpdaterQueue,
}

impl NativeApp {
    pub fn new(graphics: AppGraphics, config: AppConfig) -> Self {
        let AppGraphics {
            hwnd,
            target,
            dwrite,
        } = graphics;
        let AppConfig {
            dark,
            high_contrast,
            preview_enabled,
            endpoint,
            fake,
            paths,
            log,
        } = config;
        let mut state = State::new(!dark);
        state.card_thumbnails = load_thumbnails(&paths.thumbnails_dir());
        state.set_system_theme(dark);
        state.set_high_contrast(high_contrast);
        state.preview.available = preview_enabled;
        let mock_preview = fake.is_some();
        let a11y_queue = Arc::new(Mutex::new(Vec::new()));
        let a11y = Adapter::new(
            hwnd,
            false,
            A11yActions {
                queue: Arc::clone(&a11y_queue),
                raw_hwnd: hwnd.0 as isize,
            },
        );
        let edit = crate::ime::EditChrome::new(hwnd);
        Self {
            hwnd,
            a11y: Some(a11y),
            a11y_queue,
            edit,
            editing_sync: false,
            target,
            dwrite,
            state,
            preview: NativePreview::new(hwnd, mock_preview, paths.snapshots_dir()),
            preview_device_block: None,
            endpoint,
            fake,
            backend_shared: Arc::new(Mutex::new(Vec::new())),
            backend: None,
            paths,
            log,
            lifecycle: CloseLifecycle::default(),
            tray: None,
            tray_events: None,
            tray_commands: Vec::new(),
            updater_events: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn start_backend(&mut self) {
        let (handle, shared) =
            crate::backend::spawn(self.hwnd, self.endpoint.clone(), self.fake.clone());
        self.backend_shared = shared;
        self.backend = Some(handle);
    }

    pub fn start_shell(&mut self) {
        let queue = crate::tray::install_event_bridge(self.hwnd);
        self.tray_events = Some(queue);
        let view = tray_state(&self.state);
        let autostart = crate::autostart::autostart_enabled();
        match TrayController::new(&view, autostart) {
            Ok(tray) => {
                self.tray = Some(tray);
                self.log.write("tray ready");
            }
            Err(message) => {
                self.log.write(&format!("tray creation failed: {message}"));
                self.state
                    .record_shell_event(format!("tray creation failed: {message}"));
                self.state.error = Some(message);
            }
        }
        self.refresh_diagnostics();
    }

    pub fn sync_updater(&mut self) {
        let events: Vec<UpdaterEvent> = {
            let mut queue = self.updater_events.lock().unwrap();
            std::mem::take(&mut *queue)
        };
        if events.is_empty() {
            return;
        }
        let mut quit_for_install = false;
        for event in events {
            match event {
                UpdaterEvent::CheckDone(result) => {
                    let message = match &result {
                        Ok(Some(manifest)) => format!("update check found {}", manifest.version),
                        Ok(None) => "update check found no manifest".into(),
                        Err(message) => format!("update check failed: {message}"),
                    };
                    self.log.write(&message);
                    self.state.apply_update_check_finished(result);
                }
                UpdaterEvent::DownloadProgress { downloaded, total } => {
                    self.state.apply_update_progress(downloaded, total);
                }
                UpdaterEvent::VerifyStarted { version } => {
                    self.log
                        .write(&format!("verifying update {version} signature"));
                    self.state.update_verify_started(version);
                }
                UpdaterEvent::InstallStarted { version } => {
                    self.log
                        .write(&format!("launching update installer {version}"));
                    self.state.update_install_started(version);
                }
                UpdaterEvent::InstallLaunched => {
                    self.log
                        .write("update installer launched; exiting for update");
                    quit_for_install = true;
                }
                UpdaterEvent::Failed(message) => {
                    self.log.write(&format!("update failed: {message}"));
                    self.state.apply_update_failed(message);
                }
            }
        }
        self.refresh_diagnostics();
        self.sync_tray();
        self.request_redraw();
        if quit_for_install {
            self.quit();
        }
    }

    fn start_update_check(&mut self) {
        if let Some(reason) = self.state.update_check_disable_reason() {
            self.state.error = Some(reason);
            self.request_redraw();
            return;
        }
        self.log.write("checking for updates");
        self.state.update_check_started();
        spawn_check(self.hwnd, Arc::clone(&self.updater_events));
        self.refresh_diagnostics();
        self.sync_tray();
        self.request_redraw();
    }

    fn start_update_install(&mut self) {
        if let Some(reason) = self.state.update_install_disable_reason() {
            self.state.error = Some(reason);
            self.request_redraw();
            return;
        }
        let Some(manifest) = self.state.update.manifest.clone() else {
            self.state
                .apply_update_failed("no update manifest is available");
            self.request_redraw();
            return;
        };
        let version = manifest.version.clone();
        let destination = self.paths.updates_dir().join(manifest_file_name(&manifest));
        self.log.write(&format!(
            "downloading update {version} from {}",
            manifest.url
        ));
        self.state.update_download_started(version);
        spawn_install(
            self.hwnd,
            Arc::clone(&self.updater_events),
            manifest,
            destination,
        );
        self.refresh_diagnostics();
        self.sync_tray();
        self.request_redraw();
    }

    pub fn sync_backend(&mut self) {
        self.state.set_clock_ms(platform::now_ms());
        let events = {
            let mut queue = self.backend_shared.lock().unwrap();
            std::mem::take(&mut *queue)
        };
        if events.is_empty() {
            return;
        }
        let mut command_finished = false;
        for event in events {
            match event {
                BackendEvent::Bridge(event) => match event {
                    BridgeEvent::Connected { hello } => {
                        self.log.write(&format!(
                            "connected: {} device(s), daemon {}",
                            hello.devices.len(),
                            hello.daemon
                        ));
                        self.state.apply_hello(&hello);
                    }
                    BridgeEvent::Devices { devices } => {
                        self.log
                            .write(&format!("devices changed: {}", devices.len()));
                        self.state.apply_devices(&devices);
                    }
                    BridgeEvent::State { device, rev, state } => {
                        self.state.apply_state(&device, rev, &state);
                    }
                    BridgeEvent::Disconnected { message } => {
                        self.log.write(&format!("disconnected: {message}"));
                        self.state.disconnected(&message);
                    }
                },
                BackendEvent::CommandFinished { command, result } => {
                    command_finished = true;
                    self.log.write(&format!(
                        "command {} {}",
                        command.label(),
                        match &result {
                            Ok(()) => "ok".to_string(),
                            Err(message) => format!("failed: {message}"),
                        }
                    ));
                    if let Some(position) = self
                        .tray_commands
                        .iter()
                        .position(|queued| queued == &command)
                    {
                        self.tray_commands.remove(position);
                        self.state.tray_error = result
                            .as_ref()
                            .err()
                            .map(|message| format!("{}: {message}", command.label()));
                    }
                    self.state.apply_command_finished(&command, result);
                    let pending = self.state.take_pending_effects();
                    if !pending.is_empty() {
                        self.dispatch_effects(&pending);
                    }
                }
            }
        }
        let pending = self.state.take_pending_effects();
        if !pending.is_empty() {
            self.dispatch_effects(&pending);
        }
        self.reconcile_preview();
        if command_finished {
            self.refresh_diagnostics();
        }
        self.sync_tray();
        self.request_redraw();
    }

    fn sync_tray(&mut self) {
        let autostart = crate::autostart::autostart_enabled();
        let view = tray_state(&self.state);
        if let Some(tray) = &mut self.tray
            && let Err(message) = tray.sync(&view, autostart)
        {
            self.log.write(&format!("tray update failed: {message}"));
        }
    }

    fn refresh_diagnostics(&mut self) {
        let data = current_diagnostics(&self.state, &self.log);
        self.state.apply_diagnostics(data);
    }

    fn diagnostics_visible(&self) -> bool {
        self.state
            .panel()
            .is_some_and(|panel| panel.kind == PanelKind::Diagnostics)
    }

    fn send_tray_command(&mut self, command: UiCommand) {
        let label = command.label();
        self.log.write(&format!("tray command {label}"));
        self.tray_commands.push(command.clone());
        self.send_command(command);
        self.sync_tray();
    }

    fn send_command(&mut self, command: UiCommand) {
        self.state.apply_command_started(&command);
        let result = self
            .backend
            .as_ref()
            .map(|backend| backend.send(command.clone()))
            .unwrap_or_else(|| Err("backend is not running".into()));
        if let Err(message) = result {
            if let Some(position) = self
                .tray_commands
                .iter()
                .position(|queued| queued == &command)
            {
                self.tray_commands.remove(position);
                self.state.tray_error = Some(format!("{}: {message}", command.label()));
            }
            self.state.apply_command_finished(&command, Err(message));
            let pending = self.state.take_pending_effects();
            if !pending.is_empty() {
                self.dispatch_effects(&pending);
            }
        }
        self.request_redraw();
    }

    pub fn on_size(&mut self, width: u32, height: u32, dpi: u32) {
        self.state.on_size(width, height, dpi);
        self.log
            .write(&format!("on_size {}x{} dpi={}", width, height, dpi));
        let dpi = if dpi == 0 { 96 } else { dpi };
        let scale = dpi as f32 / 96.0;
        unsafe {
            self.target.SetDpi(dpi as f32, dpi as f32);
        }
        let size = D2D_SIZE_U {
            width: width.max(1),
            height: height.max(1),
        };
        let resized = unsafe { self.target.Resize(&size) };
        if resized.is_err() {
            self.log.write(&format!(
                "resize failed: {}x{} dpi={} scale={:.2} err={resized:?}",
                width, height, dpi, scale
            ));
        }
    }

    pub fn paint(&mut self) {
        let target = self.target.clone();
        let background = Palette::for_state(self.state.dark, self.state.high_contrast).bg;
        let (r, g, b) = background.channels();
        let clear = D2D1_COLOR_F {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        };
        unsafe {
            target.BeginDraw();
            target.Clear(Some(&clear));
        }
        let target_size = unsafe { target.GetSize() };
        {
            let mut painter = Direct2DPainter::new(target.clone(), self.dwrite.clone());
            let layout = Layout::for_client(self.state.client_w, self.state.client_h);
            let mut view = View::new(&mut painter, &mut self.state);
            draw_views(&mut view, &layout);
        }
        let end = unsafe { target.EndDraw(None, None) };
        self.log.write(&format!(
            "paint done target={}x{} end_err={}",
            target_size.width,
            target_size.height,
            end.is_err()
        ));
        if target_size.width == 0.0 || target_size.height == 0.0 || end.is_err() {
            self.log.write(&format!(
                "paint issue: target={}x{} end={end:?}",
                target_size.width, target_size.height
            ));
        }
        self.sync_edit_overlay();
        self.sync_a11y();
    }

    pub fn edit_hwnd(&self) -> Option<HWND> {
        self.edit.hwnd()
    }

    pub fn edit_color(&mut self, hdc: HDC, control: HWND) -> Option<LRESULT> {
        let palette = Palette::for_state(self.state.dark, self.state.high_contrast);
        self.edit.color_edit(hdc, control, palette)
    }

    pub fn sync_edit_overlay(&mut self) {
        let palette = Palette::for_state(self.state.dark, self.state.high_contrast);
        let dark = self.state.dark;
        let (rect, text, search) = if self.state.modal.is_none() && self.state.settings_search_focus
        {
            let rect = self.state.settings_search_rect;
            if rect.w > 0.0 && rect.h > 0.0 && !self.state.settings_query.is_empty() {
                (
                    Some(RectF::new(
                        rect.x + 4.0,
                        rect.y + 3.0,
                        (rect.w - 8.0).max(1.0),
                        (rect.h - 6.0).max(1.0),
                    )),
                    self.state.settings_query.clone(),
                    true,
                )
            } else {
                (None, String::new(), true)
            }
        } else {
            match self.state.editor_focus_view() {
                Some((index, text)) if self.state.editor_focus_index == Some(index) => {
                    (self.state.editor_focus_rect, text, false)
                }
                _ => (None, String::new(), false),
            }
        };
        self.edit.sync(
            self.hwnd,
            rect,
            &text,
            &crate::ime::EditLook {
                scale: self.state.scale,
                search,
                dark,
                palette,
            },
            &mut self.editing_sync,
        );
    }

    pub fn editing_sync_active(&self) -> bool {
        self.editing_sync
    }

    pub fn edit_text_changed(&mut self, text: String) {
        if self.state.modal.is_none() && self.state.settings_search_focus {
            self.state.settings_query = text;
        } else {
            self.state.set_editor_text(text);
        }
        self.request_redraw();
    }

    fn sync_a11y(&mut self) {
        let Some(adapter) = self.a11y.as_mut() else {
            return;
        };
        let state = &self.state;
        let events = adapter.update_if_active(|| build_tree_update(state, false));
        if let Some(events) = events {
            events.raise();
        }
    }

    pub fn a11y_focus(&mut self, focused: bool) {
        let Some(adapter) = self.a11y.as_mut() else {
            return;
        };
        if let Some(events) = adapter.update_window_focus_state(focused) {
            events.raise();
        }
    }

    pub fn sync_a11y_actions(&mut self) {
        let actions = {
            let mut queue = self.a11y_queue.lock().unwrap();
            std::mem::take(&mut *queue)
        };
        let mut effects = Vec::new();
        for (node, action) in actions {
            let Some(hit) = resolve_node_hit(&self.state, node) else {
                continue;
            };
            match action {
                Action::Focus => {
                    effects.extend(self.state.focus_hit(hit, true));
                }
                Action::Click => {
                    if matches!(hit, obsbot4windows_gui_core::model::Hit::ModalField(_)) {
                        effects.extend(self.state.focus_hit(hit, true));
                    } else {
                        effects.extend(self.state.activate_hit(hit));
                    }
                }
                _ => {}
            }
        }
        self.dispatch_effects(&effects);
        self.sync_edit_overlay();
        self.sync_a11y();
    }

    pub fn handle_getobject(&mut self, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let adapter = self.a11y.as_mut()?;
        let state = &self.state;
        let mut provider = TreeProvider { state };
        let result = adapter.handle_wm_getobject(wparam, lparam, &mut provider)?;
        Some(result.into())
    }

    pub fn refresh_system_preferences(&mut self) {
        let (dark, high_contrast) = platform::system_preferences();
        self.state.set_system_theme(dark);
        self.state.set_high_contrast(high_contrast);
        self.apply_theme(dark);
        self.log.write(&format!(
            "system preferences dark {dark} high contrast {high_contrast}"
        ));
        self.request_redraw();
    }

    pub fn sync_preview(&mut self) {
        self.preview.sync_into(&mut self.state.preview);
    }

    fn reconcile_preview(&mut self) {
        let active = self.preview.is_active();
        if !self.state.is_connected() || self.state.device_id.is_none() || !self.state.available {
            if active {
                self.preview.stop();
            }
            if self.preview.current_state() != PreviewState::Unavailable {
                self.preview
                    .note_unavailable("The camera is unavailable for preview.");
            }
            self.preview_device_block = Some(PreviewState::Unavailable);
        } else if self.state.asleep {
            if active {
                self.preview.stop();
            }
            if self.preview.current_state() != PreviewState::Asleep {
                self.preview
                    .note_asleep("The camera is asleep. Wake it before preview.");
            }
            self.preview_device_block = Some(PreviewState::Asleep);
        } else if self.preview_device_block.take().is_some() {
            self.preview.clear_blocked();
        }
        self.sync_preview();
    }

    fn cancel_active_check(&mut self) {
        if self.state.camera_check_active() {
            let now = platform::now_ms();
            self.state.set_clock_ms(now);
            let effects = self.state.cancel_camera_check(now);
            self.dispatch_effects(&effects);
        }
    }

    pub fn on_minimize(&mut self) {
        self.cancel_active_check();
        if self.preview.is_active() {
            self.preview.stop();
            self.state.last_event = "preview stopped on minimize".into();
        }
        self.sync_preview();
        self.request_redraw();
    }

    fn start_preview(&mut self, confirmed: bool) {
        if let Some(reason) = self.state.preview_start_gate() {
            self.state.error = Some(reason.clone());
            self.state.last_event = reason;
            self.request_redraw();
            return;
        }
        if !confirmed {
            let apps = external_on_air_apps(&self.state);
            if !apps.is_empty() {
                self.preview.note_conflict(apps);
                self.sync_preview();
                self.request_redraw();
                return;
            }
        }
        self.preview.start();
        self.sync_preview();
        self.request_redraw();
    }

    fn stop_preview(&mut self) {
        if self.preview.is_active() {
            self.preview.stop();
        } else {
            self.preview.clear_blocked();
        }
        self.sync_preview();
        self.request_redraw();
    }

    fn snapshot_preview(&mut self) {
        let result = self.preview.snapshot();
        self.state.apply_preview_snapshot(result);
        self.sync_preview();
        self.request_redraw();
    }

    pub fn pointer_move_at(&mut self, x: f32, y: f32, now_ms: u64) {
        let effects = self.state.pointer_move_at(x, y, now_ms);
        self.dispatch_effects(&effects);
    }

    pub fn pointer_right_down(&mut self, x: f32, y: f32) {
        let effects = self.state.pointer_right_down(x, y);
        self.dispatch_effects(&effects);
    }

    pub fn pointer_left(&mut self) {
        let effects = self.state.pointer_move(-1.0, -1.0);
        self.dispatch_effects(&effects);
    }

    pub fn tooltip_timer(&mut self) {
        let effects = self.state.tooltip_tick(platform::now_ms());
        self.dispatch_effects(&effects);
    }

    pub fn camera_check_timer(&mut self) {
        let now = platform::now_ms();
        self.state.set_clock_ms(now);
        let mut effects = self.state.camera_check_tick(now);
        effects.extend(self.state.card_recall_tick(now));
        if self.state.restart_tick(now) {
            self.request_redraw();
        }
        if !effects.is_empty() {
            self.dispatch_effects(&effects);
        } else {
            self.sync_check_timer();
        }
    }

    fn sync_check_timer(&self) {
        platform::set_check_timer(
            self.hwnd,
            self.state.camera_check_active()
                || self.state.card_recall_active()
                || self.state.restart_wait_active(),
        );
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) {
        self.state.set_clock_ms(platform::now_ms());
        let effects = self.state.pointer_down(x, y);
        self.dispatch_effects(&effects);
        if self.diagnostics_visible() {
            self.refresh_diagnostics();
            self.request_redraw();
        }
    }

    pub fn pointer_up(&mut self) {
        let effects = self.state.pointer_up();
        self.dispatch_effects(&effects);
    }

    pub fn type_char(&mut self, ch: char) {
        let effects = self.state.char_input(ch);
        self.dispatch_effects(&effects);
    }

    pub fn key_down_mod(&mut self, virtual_key: u32, shift: bool) {
        self.state.set_clock_ms(platform::now_ms());
        let effects = self.state.key_input_mod(virtual_key, shift);
        self.dispatch_effects(&effects);
        self.sync_edit_overlay();
        self.sync_a11y();
    }

    pub fn paste_clipboard(&mut self) {
        if let Some(text) = self.clipboard_text() {
            let effects = self.state.paste_text(&text);
            self.dispatch_effects(&effects);
        }
    }

    pub fn scroll(&mut self, delta: f32) {
        let effects = self.state.scroll_by(delta);
        self.dispatch_effects(&effects);
    }

    pub fn scale(&self) -> f32 {
        self.state.scale
    }

    pub fn sync_shell(&mut self) {
        let events = self
            .tray_events
            .as_ref()
            .map(|queue| std::mem::take(&mut *queue.lock().unwrap()))
            .unwrap_or_default();
        for event in events {
            match event {
                ShellEvent::Show => self.show_window("tray show"),
                ShellEvent::Menu(id) => self.handle_tray_menu(&id),
            }
        }
        self.sync_tray();
        if self.diagnostics_visible() {
            self.refresh_diagnostics();
        }
        self.request_redraw();
    }

    pub fn handle_close(&mut self) {
        match self.lifecycle.request_close() {
            CloseStep::Exit => self.quit(),
            CloseStep::Hide { first_notice } => {
                self.cancel_active_check();
                self.stop_preview();
                let saved = persist_window_placement(self.hwnd, &self.paths);
                self.log
                    .write(&format!("window closed to tray (placement saved {saved})"));
                self.state.record_shell_event("window hidden to tray");
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    if first_notice {
                        let _ = MessageBoxW(
                            Some(self.hwnd),
                            w!(
                                "OBSBot4Windows is still running in the system tray. Use Quit in the tray menu to exit."
                            ),
                            w!("OBSBot4Windows"),
                            MB_OK | MB_ICONINFORMATION,
                        );
                    }
                }
                self.sync_tray();
            }
        }
    }

    pub fn show_window(&mut self, reason: &str) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.log.write(&format!("window shown ({reason})"));
        self.state.record_shell_event("window shown");
        self.request_redraw();
    }

    fn handle_tray_menu(&mut self, id: &str) {
        let view = tray_state(&self.state);
        match id {
            "show" => self.show_window("tray show"),
            "wake-sleep" => {
                if let Some(device) = view.device_id
                    && view.action_enabled
                {
                    let action = view.wake_action;
                    if action == "sleep" {
                        self.stop_preview();
                    }
                    self.log.write(&format!("tray {action} for {device}"));
                    self.send_tray_command(UiCommand::Act {
                        action: action.into(),
                        params: json!({}),
                    });
                }
            }
            "stop-tracking" => {
                if let Some(device) = view.device_id
                    && view.stop_tracking_enabled
                {
                    self.log.write(&format!("tray stop tracking for {device}"));
                    self.send_tray_command(UiCommand::Set {
                        path: "tracking.mode".into(),
                        value: json!("static"),
                    });
                }
            }
            "autostart" => {
                let next = !crate::autostart::autostart_enabled();
                self.set_autostart(next);
            }
            "updates" => self.start_update_check(),
            "updates-install" => self.start_update_install(),
            "quit" => self.quit(),
            other if other.starts_with("tracking:") => {
                let mode = other["tracking:".len()..].to_string();
                if let Some(device) = view.device_id
                    && view.tracking_modes.iter().any(|item| item.key == mode)
                {
                    self.log
                        .write(&format!("tray tracking.mode {mode} for {device}"));
                    self.send_tray_command(UiCommand::Set {
                        path: "tracking.mode".into(),
                        value: json!(mode),
                    });
                }
            }
            other if other.starts_with("preset:") => {
                let slot = other["preset:".len()..].parse::<u64>();
                if let (Ok(slot), Some(device)) = (slot, view.device_id)
                    && view.presets.iter().any(|item| item.key == slot.to_string())
                {
                    self.log
                        .write(&format!("tray preset.recall slot {slot} for {device}"));
                    self.send_tray_command(UiCommand::Act {
                        action: "preset.recall".into(),
                        params: json!({ "slot": slot }),
                    });
                }
            }
            _ => {}
        }
    }

    fn set_autostart(&mut self, enabled: bool) {
        match crate::autostart::set_autostart(enabled) {
            Ok(actual) => {
                self.state.diagnostics.autostart = actual;
                self.state.error = None;
                self.log.write(&format!(
                    "Start with Windows {}",
                    if actual { "enabled" } else { "disabled" }
                ));
                self.state.record_shell_event(format!(
                    "Start with Windows {}",
                    if actual { "enabled" } else { "disabled" }
                ));
            }
            Err(message) => {
                self.log
                    .write(&format!("Start with Windows change failed: {message}"));
                self.state
                    .record_shell_event(format!("Start with Windows change failed: {message}"));
                self.state.error = Some(message);
            }
        }
        self.refresh_diagnostics();
        self.sync_tray();
        self.request_redraw();
    }

    fn open_url(&mut self, url: &str) {
        match launch_project_link(url) {
            Ok(()) => {
                self.log.write(&format!("opened link {url}"));
                self.state.record_shell_event(format!("opened {url}"));
                self.state.error = None;
            }
            Err(message) => {
                self.log.write(&format!("open link failed: {message}"));
                self.state
                    .record_shell_event(format!("open link failed: {message}"));
                self.state.error = Some(message);
            }
        }
        self.request_redraw();
    }

    pub fn quit(&mut self) {
        self.lifecycle.begin_quit();
        self.log.write("quit");
        self.stop_preview();
        let saved = persist_window_placement(self.hwnd, &self.paths);
        self.log.write(&format!("placement saved on quit: {saved}"));
        if let Some(tray) = self.tray.take() {
            drop(tray);
        }
        crate::tray::release_event_handlers();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    pub fn save_window_placement_now(&mut self) {
        let saved = persist_window_placement(self.hwnd, &self.paths);
        if !saved {
            self.log.write("window placement could not be saved");
        }
    }

    pub fn shutdown(&mut self) {
        let saved = persist_window_placement(self.hwnd, &self.paths);
        self.log
            .write(&format!("shutdown (placement saved {saved})"));
        self.edit.release();
        self.preview.stop_if_active();
        self.sync_preview();
        if let Some(tray) = self.tray.take() {
            drop(tray);
        }
        crate::tray::release_event_handlers();
        if let Some(mut backend) = self.backend.take() {
            backend.stop();
        }
    }

    fn dispatch_effects(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::CaptureCardThumbnail { cache_key, .. } => {
                    let result = self
                        .preview
                        .capture_thumbnail(&self.paths.thumbnails_dir(), cache_key);
                    match &result {
                        Ok(path) => self.log.write(&format!("thumbnail saved {path}")),
                        Err(message) => self.log.write(&format!("thumbnail failed: {message}")),
                    }
                    let effects = self.state.apply_card_thumbnail(cache_key.clone(), result);
                    self.request_redraw();
                    let _ = effects;
                }
                Effect::ClearCardThumbnails => {
                    if let Err(message) = clear_thumbnails(&self.paths.thumbnails_dir()) {
                        self.log
                            .write(&format!("thumbnail cleanup failed: {message}"));
                    } else {
                        self.log.write("cleared cached thumbnails");
                    }
                    self.state.clear_card_thumbnail_state();
                    self.request_redraw();
                }
                Effect::ThemeChanged(dark) => self.apply_theme(*dark),
                Effect::PreviewStart { confirmed } => self.start_preview(*confirmed),
                Effect::PreviewStop => self.stop_preview(),
                Effect::PreviewSnapshot => self.snapshot_preview(),
                Effect::SetAutostart(enabled) => self.set_autostart(*enabled),
                Effect::CopyText(text) => {
                    self.set_clipboard_text(text);
                    self.log.write("copied diagnostics text");
                }
                Effect::OpenUrl(url) => self.open_url(url),
                Effect::ExportProfile => self.export_profile(),
                Effect::ImportProfile => self.import_profile(),
                Effect::SaveCameraCheckReport(json) => self.save_camera_check_report(json),
                Effect::ExportSupportBundle => self.export_support_bundle(),
                Effect::CheckForUpdates => self.start_update_check(),
                Effect::InstallUpdate => self.start_update_install(),
                Effect::Redraw => self.request_redraw(),
                Effect::Command(command) => self.send_command(command.clone()),
            }
        }
        self.sync_check_timer();
        self.sync_edit_overlay();
        self.sync_a11y();
    }

    fn export_support_bundle(&mut self) {
        let created_at_ms = wall_clock_ms();
        match crate::support::export_support_bundle(&self.state, &self.paths, created_at_ms) {
            Ok((path, bytes)) => {
                let message = format!("support bundle saved to {} ({bytes} bytes)", path.display());
                self.log.write(&message);
                self.state.apply_support_bundle_saved(
                    path.display().to_string(),
                    bytes,
                    created_at_ms,
                );
            }
            Err(message) => {
                self.log
                    .write(&format!("support bundle export failed: {message}"));
                self.state.apply_support_bundle_failed(message);
            }
        }
        self.request_redraw();
    }

    fn save_camera_check_report(&mut self, json: &str) {
        let Some(dir) = self
            .paths
            .log_file()
            .parent()
            .map(|parent| parent.to_path_buf())
        else {
            return;
        };
        if let Err(error) = std::fs::create_dir_all(&dir) {
            self.log
                .write(&format!("camera check report dir failed: {error}"));
            return;
        }
        let latest = dir.join("camera-check-latest.json");
        match std::fs::write(&latest, json) {
            Ok(()) => {
                let check_id = serde_json::from_str::<serde_json::Value>(json)
                    .ok()
                    .and_then(|value| value.get("check_id").and_then(serde_json::Value::as_u64));
                if let Some(id) = check_id {
                    let _ = std::fs::write(dir.join(format!("camera-check-{id}.json")), json);
                }
                let message = format!("camera check report saved to {}", latest.display());
                self.log.write(&message);
                self.state.record_shell_event("camera check report saved");
            }
            Err(error) => {
                let message = format!("camera check report save failed: {error}");
                self.log.write(&message);
                self.state.record_shell_event(message.clone());
                self.state.error = Some(message);
            }
        }
    }

    fn export_profile(&mut self) {
        let Some(path) = self.file_dialog(true) else {
            self.state.record_shell_event("profile export cancelled");
            self.request_redraw();
            return;
        };
        let json = match self.state.profile_export_json() {
            Ok(json) => json,
            Err(message) => {
                self.log.write(&format!("profile export failed: {message}"));
                self.state
                    .record_shell_event(format!("profile export failed: {message}"));
                self.state.error = Some(message);
                self.request_redraw();
                return;
            }
        };
        match std::fs::write(&path, json) {
            Ok(()) => {
                let message = format!("profile exported to {}", path.display());
                self.log.write(&message);
                self.state.record_shell_event(message);
                self.state.last_event = "profile exported".into();
            }
            Err(error) => {
                let message = format!("profile export failed: {error}");
                self.log.write(&message);
                self.state.record_shell_event(message.clone());
                self.state.error = Some(message);
            }
        }
        self.request_redraw();
    }

    fn import_profile(&mut self) {
        let Some(path) = self.file_dialog(false) else {
            self.state.record_shell_event("profile import cancelled");
            self.request_redraw();
            return;
        };
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "profile.json".into());
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.log
                    .write(&format!("profile import read {}", path.display()));
                let effects = self.state.begin_profile_import(&text, &file_name);
                self.dispatch_effects(&effects);
            }
            Err(error) => {
                let message = format!("profile read failed: {error}");
                self.log.write(&message);
                self.state.record_shell_event(message.clone());
                self.state.error = Some(message);
                self.request_redraw();
            }
        }
    }

    fn file_dialog(&mut self, save: bool) -> Option<PathBuf> {
        let mut buffer = vec![0u16; 260];
        let filter = w!("JSON profile (*.json)\0*.json\0All files (*.*)\0*.*\0\0");
        let title = if save {
            w!("Save profile")
        } else {
            w!("Open profile")
        };
        let flags = if save {
            OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        } else {
            OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        };
        let mut dialog = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: self.hwnd,
            lpstrFilter: filter,
            lpstrFile: windows::core::PWSTR(buffer.as_mut_ptr()),
            nMaxFile: buffer.len() as u32,
            lpstrTitle: title,
            Flags: flags,
            lpstrDefExt: w!("json"),
            ..Default::default()
        };
        let accepted = unsafe {
            if save {
                GetSaveFileNameW(&mut dialog)
            } else {
                GetOpenFileNameW(&mut dialog)
            }
        };
        if !accepted.as_bool() {
            return None;
        }
        let length = buffer
            .iter()
            .position(|value| *value == 0)
            .unwrap_or(buffer.len());
        Some(PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
    }
}

impl Host for NativeApp {
    fn apply_theme(&mut self, dark: bool) {
        self.state.set_system_theme(dark);
        unsafe {
            platform::apply_theme(self.hwnd, dark);
        }
    }

    fn start_preview(&mut self, confirmed: bool) {
        self.start_preview(confirmed);
    }

    fn stop_preview(&mut self) {
        self.stop_preview();
    }

    fn snapshot_preview(&mut self) {
        self.snapshot_preview();
    }

    fn request_redraw(&mut self) {
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn clipboard_text(&self) -> Option<String> {
        unsafe {
            OpenClipboard(Some(self.hwnd)).ok()?;
            let result = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
                let global = HGLOBAL(handle.0);
                let pointer = GlobalLock(global) as *const u16;
                if pointer.is_null() {
                    return None;
                }
                let mut length = 0;
                while *pointer.add(length) != 0 {
                    length += 1;
                }
                let slice = std::slice::from_raw_parts(pointer, length);
                let value = String::from_utf16_lossy(slice);
                let _ = GlobalUnlock(global);
                Some(value)
            })();
            let _ = CloseClipboard();
            result
        }
    }

    fn set_clipboard_text(&mut self, text: &str) {
        unsafe {
            if OpenClipboard(Some(self.hwnd)).is_err() {
                return;
            }
            let _ = EmptyClipboard();
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            if let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
                let pointer = GlobalLock(global) as *mut u16;
                if !pointer.is_null() {
                    ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
                    let _ = GlobalUnlock(global);
                    let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(global.0)));
                }
            }
            let _ = CloseClipboard();
        }
    }

    fn choose_file(&mut self) -> Option<PathBuf> {
        self.file_dialog(false)
    }

    fn save_file(&mut self) -> Option<PathBuf> {
        self.file_dialog(true)
    }
}

fn external_on_air_apps(state: &State) -> Vec<String> {
    let own = std::env::current_exe().ok().and_then(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_ascii_lowercase())
    });
    let mut apps = Vec::new();
    for name in &state.on_air_apps {
        let lower = name.to_ascii_lowercase();
        if !name.is_empty() && own.as_deref() != Some(lower.as_str()) && !apps.contains(name) {
            apps.push(name.clone());
        }
    }
    apps.sort();
    apps
}
