use super::*;

impl NativeApp {
    pub fn sync_shell(&mut self) {
        let events = self
            .tray_events
            .as_ref()
            .map(|queue| std::mem::take(&mut *crate::sync::lock(queue)))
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
                self.request_preview_stop(None);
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

    pub(super) fn handle_tray_menu(&mut self, id: &str) {
        let view = tray_state(&self.state);
        match id {
            "show" => self.show_window("tray show"),
            "wake-sleep" => {
                if let Some(device) = view.device_id
                    && view.action_enabled
                {
                    let action = view.wake_action;
                    let command = UiCommand::Act {
                        action: action.into(),
                        params: json!({}),
                    };
                    self.log.write(&format!("tray {action} for {device}"));
                    if action == "sleep" && self.state.preview.is_active() {
                        let effects = self.state.request_preview_stop(Some(command));
                        self.dispatch_effects(&effects);
                        self.sync_tray();
                    } else {
                        self.send_tray_command(command);
                    }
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
            "updates" => {
                let effects = self
                    .state
                    .activate_hit(obsbot4windows_gui_core::model::Hit::UpdateCheck);
                self.dispatch_effects(&effects);
            }
            "updates-install" => {
                let effects = self
                    .state
                    .activate_hit(obsbot4windows_gui_core::model::Hit::UpdateInstall);
                self.dispatch_effects(&effects);
            }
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

    pub(super) fn set_autostart(&mut self, enabled: bool) {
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

    pub(super) fn open_url(&mut self, url: &str) {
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
        if self.quit_pending {
            return;
        }
        self.lifecycle.begin_quit();
        self.log.write("quit");
        self.cancel_active_check();
        let effects = self.state.request_preview_stop(None);
        self.dispatch_effects(&effects);
        if self.state.preview_stop_pending() {
            self.quit_pending = true;
            self.log
                .write("quit waiting for tracking pause and preview stop");
            return;
        }
        self.finish_quit();
    }

    pub(super) fn finish_quit(&mut self) {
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
}
