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
use std::fs;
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

mod editor;
mod effects;
mod lifecycle;
mod preferences;
mod preview;
mod shell_actions;
mod updater;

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
        crate::sync::lock(&self.queue).push((request.target_node, request.action));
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
    preferences: obsbot4windows_gui_core::preferences::AppPreferences,
    window_active: bool,
    auto_paused_preview: bool,
    full_width_px: Option<i32>,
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
    quit_pending: bool,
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
        let preferences = preferences::load_preferences(&paths);
        state.pause_preview_inactive = preferences.pause_preview_inactive;
        state.compact_mode = preferences.compact_mode;
        state.preview.requested_format_key = preferences.preview_format.clone().unwrap_or_default();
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
        let preview = NativePreview::new(hwnd, mock_preview, paths.snapshots_dir());
        if let Some(key) = preferences.preview_format.as_deref() {
            preview.set_format(key);
        }
        Self {
            hwnd,
            a11y: Some(a11y),
            a11y_queue,
            edit,
            editing_sync: false,
            target,
            dwrite,
            state,
            preview,
            preview_device_block: None,
            preferences,
            window_active: true,
            auto_paused_preview: false,
            full_width_px: None,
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
            quit_pending: false,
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

    pub fn sync_backend(&mut self) {
        self.state.set_clock_ms(platform::now_ms());
        let events = {
            let mut queue = crate::sync::lock(&self.backend_shared);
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
        self.maybe_resume_auto_paused_preview();
        if self.quit_pending && !self.state.preview_stop_pending() {
            self.quit_pending = false;
            self.finish_quit();
            return;
        }
        if command_finished || self.diagnostics_visible() {
            self.refresh_diagnostics();
        }
        self.sync_tray();
        self.request_redraw();
    }

    pub fn on_size(&mut self, width: u32, height: u32, dpi: u32) {
        self.state.on_size(width, height, dpi);
        let dpi = if dpi == 0 { 96 } else { dpi };
        unsafe {
            self.target.SetDpi(dpi as f32, dpi as f32);
        }
        let size = D2D_SIZE_U {
            width: width.max(1),
            height: height.max(1),
        };
        if let Err(error) = unsafe { self.target.Resize(&size) } {
            self.log.write(&format!(
                "resize failed: {width}x{height} dpi={dpi} err={error:?}"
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
        {
            let mut painter = Direct2DPainter::new(target.clone(), self.dwrite.clone());
            let layout = Layout::for_state(&self.state);
            let mut view = View::new(&mut painter, &mut self.state);
            draw_views(&mut view, &layout);
        }
        let end = unsafe { target.EndDraw(None, None) };
        if end.is_err() {
            self.log.write(&format!("paint end failed: {end:?}"));
        }
        self.sync_edit_overlay();
        self.sync_a11y();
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

    pub(super) fn sync_check_timer(&self) {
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

    pub fn pointer_double_click(&mut self, x: f32, y: f32) {
        self.state.set_clock_ms(platform::now_ms());
        let effects = self.state.pointer_double_click(x, y);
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
        if self.diagnostics_visible() {
            self.refresh_diagnostics();
        }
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
