use super::*;
use obsbot4windows_gui_core::preferences::AppPreferences;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsZoomed, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
};

pub(super) fn load_preferences(paths: &AppPaths) -> AppPreferences {
    fs::read_to_string(paths.preferences_file())
        .map(|text| AppPreferences::decode(&text))
        .unwrap_or_default()
}

impl NativeApp {
    pub(super) fn save_preferences(&mut self) {
        let file = self.paths.preferences_file();
        if let Some(parent) = file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(error) = fs::write(&file, self.preferences.encode()) {
            self.log
                .write(&format!("preferences could not be saved: {error}"));
        }
    }

    pub(super) fn on_preferences_changed(&mut self) {
        self.preferences.preview_format =
            Some(self.state.preview.requested_format_key.clone()).filter(|key| !key.is_empty());
        self.preferences.pause_preview_inactive = self.state.pause_preview_inactive;
        self.preferences.compact_mode = self.state.compact_mode;
        self.save_preferences();
        if !self.state.pause_preview_inactive {
            self.maybe_resume_auto_paused_preview();
        }
    }

    pub(super) fn on_compact_mode_changed(&mut self, compact: bool) {
        self.preferences.compact_mode = compact;
        self.save_preferences();
        unsafe {
            let scale = (GetDpiForWindow(self.hwnd).max(96) as f32) / 96.0;
            if IsZoomed(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            let mut rect = windows::Win32::Foundation::RECT::default();
            if GetWindowRect(self.hwnd, &mut rect).is_err() {
                return;
            }
            let current_w = rect.right - rect.left;
            let current_h = rect.bottom - rect.top;
            let width = if compact {
                if self.full_width_px.is_none() {
                    self.full_width_px = Some(current_w);
                }
                (760.0 * scale).round() as i32
            } else {
                self.full_width_px
                    .take()
                    .unwrap_or_else(|| (1180.0 * scale).round() as i32)
            };
            let min_width = (crate::window_state::minimum_track_size(self.hwnd).0).max(width);
            let _ = SetWindowPos(
                self.hwnd,
                None,
                rect.left,
                rect.top,
                min_width.max((640.0 * scale).round() as i32),
                current_h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        self.request_redraw();
    }

    pub(crate) fn on_window_active(&mut self, active: bool) {
        if self.window_active == active {
            return;
        }
        self.window_active = active;
        if active {
            self.maybe_resume_auto_paused_preview();
            return;
        }
        if self.state.pause_preview_inactive && self.preview.is_active() {
            self.auto_paused_preview = true;
            self.log.write("pausing preview while window inactive");
            self.state.last_event = "pausing preview while window inactive".into();
            self.request_preview_stop(None);
        }
    }

    pub(super) fn maybe_resume_auto_paused_preview(&mut self) {
        if !self.auto_paused_preview
            || !self.window_active
            || !self.state.pause_preview_inactive
            || self.state.preview_stop_pending()
            || self.preview.is_active()
        {
            return;
        }
        self.auto_paused_preview = false;
        if self.state.preview_start_gate().is_some() {
            return;
        }
        self.log.write("resuming preview after window reactivated");
        self.state.last_event = "resuming preview after window reactivated".into();
        self.start_preview(false);
    }
}
