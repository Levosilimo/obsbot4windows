use super::*;

impl NativeApp {
    pub(super) fn sync_tray(&mut self) {
        let autostart = crate::autostart::autostart_enabled();
        let view = tray_state(&self.state);
        if let Some(tray) = &mut self.tray
            && let Err(message) = tray.sync(&view, autostart)
        {
            self.log.write(&format!("tray update failed: {message}"));
        }
    }

    pub(super) fn refresh_diagnostics(&mut self) {
        let data = current_diagnostics(&self.state, &self.log);
        self.state.apply_diagnostics(data);
    }

    pub(super) fn diagnostics_visible(&self) -> bool {
        self.state
            .panel()
            .is_some_and(|panel| panel.kind == PanelKind::Diagnostics)
    }

    pub(super) fn send_tray_command(&mut self, command: UiCommand) {
        let label = command.label();
        self.log.write(&format!("tray command {label}"));
        self.tray_commands.push(command.clone());
        self.send_command(command);
        self.sync_tray();
    }

    pub(super) fn send_command(&mut self, command: UiCommand) {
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
}
