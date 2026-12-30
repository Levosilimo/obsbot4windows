use super::*;

impl NativeApp {
    pub fn sync_preview(&mut self) {
        self.preview.sync_into(&mut self.state.preview);
    }

    pub(super) fn reconcile_preview(&mut self) {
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

    pub(super) fn cancel_active_check(&mut self) {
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
            self.state.last_event = "stopping preview on minimize".into();
            self.request_preview_stop(None);
        }
        self.sync_preview();
        self.request_redraw();
    }

    pub(super) fn request_preview_stop(&mut self, after: Option<UiCommand>) {
        if self.window_active {
            self.auto_paused_preview = false;
        }
        let effects = self.state.request_preview_stop(after);
        self.dispatch_effects(&effects);
        self.sync_preview();
        self.request_redraw();
    }

    pub(super) fn start_preview(&mut self, confirmed: bool) {
        self.auto_paused_preview = false;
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

    pub(super) fn set_preview_format(&mut self, key: String) {
        self.preview.set_format(&key);
        self.preferences.preview_format = Some(key.clone()).filter(|key| !key.is_empty());
        self.save_preferences();
        self.log.write(&format!("preview format selected {key:?}"));
        self.request_redraw();
    }

    pub(super) fn stop_preview(&mut self) {
        if self.preview.is_active() {
            self.preview.stop();
        } else {
            self.preview.clear_blocked();
        }
        self.sync_preview();
        self.request_redraw();
    }

    pub(super) fn snapshot_preview(&mut self) {
        let result = self.preview.snapshot();
        self.state.apply_preview_snapshot(result);
        self.sync_preview();
        self.request_redraw();
    }
}
