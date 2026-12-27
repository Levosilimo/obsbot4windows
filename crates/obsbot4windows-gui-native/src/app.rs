use crate::backend::{BackendEvent, BackendHandle};
use crate::painter::Direct2DPainter;
use crate::platform;
use crate::preview::NativePreview;
use obsbot4windows_gui_bridge::BridgeEvent;
use obsbot4windows_gui_core::host::Host;
use obsbot4windows_gui_core::layout::Layout;
use obsbot4windows_gui_core::model::{Effect, State, UiCommand};
use obsbot4windows_gui_core::preview::PreviewState;
use obsbot4windows_gui_core::theme::Palette;
use obsbot4windows_gui_core::view::View;
use obsbot4windows_gui_core::views::draw_views;
use std::path::PathBuf;
use std::ptr;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Direct2D::Common::{D2D_SIZE_U, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget;
use windows::Win32::Graphics::DirectWrite::IDWriteFactory;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::core::w;

pub struct NativeApp {
    hwnd: HWND,
    target: ID2D1HwndRenderTarget,
    dwrite: IDWriteFactory,
    state: State,
    preview: NativePreview,
    preview_device_block: Option<PreviewState>,
    endpoint: PathBuf,
    fake: Option<Vec<String>>,
    backend_shared: Arc<Mutex<Vec<BackendEvent>>>,
    backend: Option<BackendHandle>,
}

impl NativeApp {
    pub fn new(
        hwnd: HWND,
        target: ID2D1HwndRenderTarget,
        dwrite: IDWriteFactory,
        light: bool,
        preview_enabled: bool,
        endpoint: PathBuf,
        fake: Option<Vec<String>>,
    ) -> Self {
        let mut state = State::new(light);
        state.preview.available = preview_enabled;
        let mock_preview = fake.is_some();
        Self {
            hwnd,
            target,
            dwrite,
            state,
            preview: NativePreview::new(hwnd, mock_preview, snapshots_dir()),
            preview_device_block: None,
            endpoint,
            fake,
            backend_shared: Arc::new(Mutex::new(Vec::new())),
            backend: None,
        }
    }

    pub fn start_backend(&mut self) {
        let (handle, shared) =
            crate::backend::spawn(self.hwnd, self.endpoint.clone(), self.fake.clone());
        self.backend_shared = shared;
        self.backend = Some(handle);
    }

    pub fn sync_backend(&mut self) {
        let events = {
            let mut queue = self.backend_shared.lock().unwrap();
            std::mem::take(&mut *queue)
        };
        if events.is_empty() {
            return;
        }
        for event in events {
            match event {
                BackendEvent::Bridge(event) => match event {
                    BridgeEvent::Connected { hello } => self.state.apply_hello(&hello),
                    BridgeEvent::Devices { devices } => self.state.apply_devices(&devices),
                    BridgeEvent::State { device, rev, state } => {
                        self.state.apply_state(&device, rev, &state)
                    }
                    BridgeEvent::Disconnected { message } => self.state.disconnected(&message),
                },
                BackendEvent::CommandFinished { command, result } => {
                    self.state.apply_command_finished(&command, result)
                }
            }
        }
        self.reconcile_preview();
        self.request_redraw();
    }

    fn send_command(&mut self, command: UiCommand) {
        self.state.apply_command_started(&command);
        let result = self
            .backend
            .as_ref()
            .map(|backend| backend.send(command.clone()))
            .unwrap_or_else(|| Err("backend is not running".into()));
        if let Err(message) = result {
            self.state.apply_command_finished(&command, Err(message));
        }
        self.request_redraw();
    }

    pub fn on_size(&mut self, width: u32, height: u32, dpi: u32) {
        self.state.on_size(width, height, dpi);
        let size = D2D_SIZE_U {
            width: width.max(1),
            height: height.max(1),
        };
        let _ = unsafe { self.target.Resize(&size) };
    }

    pub fn paint(&mut self) {
        let target = self.target.clone();
        let background = Palette::for_theme(self.state.dark).bg;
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
            let layout = Layout::for_client(self.state.client_w, self.state.client_h);
            let mut view = View::new(&mut painter, &mut self.state);
            draw_views(&mut view, &layout);
        }
        unsafe {
            let _ = target.EndDraw(None, None);
        }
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

    pub fn on_minimize(&mut self) {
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

    pub fn pointer_move(&mut self, x: f32, y: f32) {
        let effects = self.state.pointer_move(x, y);
        self.dispatch_effects(&effects);
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) {
        let effects = self.state.pointer_down(x, y);
        self.dispatch_effects(&effects);
    }

    pub fn pointer_up(&mut self) {
        let effects = self.state.pointer_up();
        self.dispatch_effects(&effects);
    }

    pub fn type_char(&mut self, ch: char) {
        let effects = self.state.char_input(ch);
        self.dispatch_effects(&effects);
    }

    pub fn key_down(&mut self, virtual_key: u32) {
        let effects = self.state.key_input(virtual_key);
        self.dispatch_effects(&effects);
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

    pub fn shutdown(&mut self) {
        self.preview.stop_if_active();
        self.sync_preview();
        if let Some(mut backend) = self.backend.take() {
            backend.stop();
        }
    }

    fn dispatch_effects(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::ThemeChanged(dark) => self.apply_theme(*dark),
                Effect::PreviewStart { confirmed } => self.start_preview(*confirmed),
                Effect::PreviewStop => self.stop_preview(),
                Effect::PreviewSnapshot => self.snapshot_preview(),
                Effect::Redraw => self.request_redraw(),
                Effect::Command(command) => self.send_command(command.clone()),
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

fn snapshots_dir() -> PathBuf {
    let root = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    root.join("dev.levosilimo.obsbot4windows").join("snapshots")
}
