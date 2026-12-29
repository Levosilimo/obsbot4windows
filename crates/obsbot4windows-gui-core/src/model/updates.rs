use super::*;

impl State {
    pub fn undo_reason(&self) -> Option<String> {
        let undo = self.settings_undo.as_ref()?;
        let Some(field) = self.field(&undo.path) else {
            return Some("setting is no longer available".into());
        };
        if let Some(reason) = self.field_disable_reason(&undo.path) {
            return Some(reason);
        }
        match crate::editor::parse_setting_draft(field, &undo.previous) {
            Ok(_) => None,
            Err(message) => Some(format!("previous value is no longer valid: {message}")),
        }
    }

    pub fn undo_change(&self) -> Option<&UndoChange> {
        self.settings_undo.as_ref()
    }

    pub fn clear_session_undo(&mut self) {
        self.settings_undo = None;
        self.pending_undo = None;
        self.undo_in_flight = false;
    }

    pub fn set_settings_query(&mut self, query: String) -> Vec<Effect> {
        self.settings_query = query;
        vec![Effect::Redraw]
    }

    pub fn apply_diagnostics(&mut self, data: DiagnosticsData) {
        self.diagnostics = data;
    }

    pub fn apply_support_bundle_saved(&mut self, path: String, bytes: usize, created_at_ms: u64) {
        self.support_bundle = Some(SupportBundleOutcome {
            path: path.clone(),
            bytes,
            created_at_ms,
        });
        self.last_event = format!("support bundle saved {path}");
        self.error = None;
        self.record_event("support bundle exported");
    }

    pub fn apply_support_bundle_failed(&mut self, message: String) {
        self.error = Some(format!("support bundle export failed: {message}"));
        self.record_event(format!("support bundle failed: {message}"));
    }

    pub fn update_check_disable_reason(&self) -> Option<String> {
        self.update
            .busy()
            .then(|| "update already in progress".to_string())
    }

    pub fn update_install_disable_reason(&self) -> Option<String> {
        if let Some(reason) = self.update_check_disable_reason() {
            return Some(reason);
        }
        self.update
            .available_version()
            .is_none()
            .then(|| "no update available; check for updates first".to_string())
    }

    pub fn update_check_started(&mut self) {
        self.error = None;
        self.update.check_started();
        self.last_event = "checking for updates".into();
        self.record_event("update check started");
    }

    pub fn apply_update_check_finished(&mut self, result: Result<Option<UpdateManifest>, String>) {
        let event = match &result {
            Ok(Some(manifest)) => format!("update check result {}", manifest.version),
            Ok(None) => "update check up to date".into(),
            Err(message) => format!("update check failed: {message}"),
        };
        self.update.check_finished(result);
        self.last_event = event.clone();
        self.record_event(event);
    }

    pub fn update_download_started(&mut self, version: impl Into<String>) {
        let version = version.into();
        self.update.download_started(version.clone());
        self.last_event = format!("downloading update {version}");
        self.record_event(format!("update download started {version}"));
    }

    pub fn apply_update_progress(&mut self, downloaded: u64, total: Option<u64>) {
        self.update.download_progress(downloaded, total);
        self.last_event = self.update.summary();
    }

    pub fn update_verify_started(&mut self, version: impl Into<String>) {
        let version = version.into();
        self.update.verify_started(version.clone());
        self.last_event = format!("verifying update {version}");
        self.record_event(format!("update verify started {version}"));
    }

    pub fn update_install_started(&mut self, version: impl Into<String>) {
        let version = version.into();
        self.update.install_started(version.clone());
        self.last_event = format!("installing update {version}");
        self.record_event(format!("update install started {version}"));
    }

    pub fn apply_update_installed(&mut self, version: impl Into<String>) {
        let version = version.into();
        self.update.installed(version.clone());
        self.last_event = format!("update {version} installed");
        self.record_event(format!("update installed {version}"));
    }

    pub fn apply_update_failed(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.error = Some(format!("update failed: {message}"));
        self.update.failed(message.clone());
        self.last_event = format!("update failed: {message}");
        self.record_event(format!("update failed: {message}"));
    }

    pub fn support_bundle_path(&self) -> Option<&str> {
        self.support_bundle
            .as_ref()
            .map(|bundle| bundle.path.as_str())
    }

    pub fn record_shell_event(&mut self, event: impl Into<String>) {
        let event = event.into();
        self.last_event = event.clone();
        self.record_event(event);
    }

    pub(crate) fn record_event(&mut self, event: impl Into<String>) {
        let message = event.into();
        let kind = activity_kind(&message);
        self.events.push(ActivityEvent {
            timestamp_ms: self.clock_ms,
            kind: kind.to_string(),
            message,
        });
        if self.events.len() > 40 {
            let overflow = self.events.len() - 40;
            self.events.drain(..overflow);
        }
    }

    pub fn restart_wait_active(&self) -> bool {
        self.restart_wait.is_some()
    }

    pub fn restart_remaining_ms(&self) -> Option<u64> {
        let wait = self.restart_wait.as_ref()?;
        let elapsed = self.clock_ms.saturating_sub(wait.started_ms);
        Some(RESTART_EXPECTED_MS.saturating_sub(elapsed))
    }

    pub fn restart_wait_label(&self) -> Option<&str> {
        self.restart_wait.as_ref().map(|wait| wait.label.as_str())
    }

    pub fn restart_tick(&mut self, now: u64) -> bool {
        self.clock_ms = now;
        let Some(mut wait) = self.restart_wait.take() else {
            return false;
        };
        let elapsed = now.saturating_sub(wait.started_ms);
        if elapsed >= RESTART_MAX_WAIT_MS {
            self.record_event("camera restart wait ended");
            return true;
        }
        let second = RESTART_EXPECTED_MS.saturating_sub(elapsed) / 1000;
        let changed = second != wait.display_second;
        wait.display_second = second;
        self.restart_wait = Some(wait);
        changed
    }

    pub(crate) fn observe_restart_state(&mut self) {
        let Some(wait) = self.restart_wait.as_mut() else {
            return;
        };
        if !self.available {
            wait.saw_unavailable = true;
        } else if wait.saw_unavailable {
            self.restart_wait = None;
            self.record_event("camera reconnected after restart");
        }
    }

    pub(super) fn restart_target(&self, command: &UiCommand) -> Option<(String, String)> {
        match command {
            UiCommand::Set { path, .. } => {
                let field = self.field(path)?;
                field
                    .warnings
                    .iter()
                    .any(|warning| warning == "restart")
                    .then(|| (path.clone(), field.label.clone().to_lowercase()))
            }
            UiCommand::Act { action, .. } => {
                let action_view = self.action(action)?;
                action_view
                    .warning
                    .iter()
                    .any(|warning| warning == "restart")
                    .then(|| (action.clone(), action_view.label.clone().to_lowercase()))
            }
            UiCommand::GetState => None,
        }
    }

    fn command_target(&self, command: &UiCommand) -> String {
        match command {
            UiCommand::Set { path, .. } => self
                .field(path)
                .map(|field| field.label.clone())
                .unwrap_or_else(|| path.clone()),
            UiCommand::Act { action, .. } => self
                .action(action)
                .map(|action| action.label.clone())
                .unwrap_or_else(|| action.clone()),
            UiCommand::GetState => "refresh state".into(),
        }
    }

    pub(crate) fn fail_local(&mut self, reason: String) -> Vec<Effect> {
        self.error = Some(reason.clone());
        self.last_event = reason.clone();
        self.record_event(format!("error: {reason}"));
        vec![Effect::Redraw]
    }

    pub(crate) fn fail_local_public(&mut self, reason: String) -> Vec<Effect> {
        self.fail_local(reason)
    }

    pub fn set_clock_ms(&mut self, now_ms: u64) {
        self.clock_ms = now_ms;
    }

    pub fn apply_command_started(&mut self, command: &UiCommand) {
        self.error = None;
        self.last_event = format!("sending {}", command.label());
        self.command_in_flight = Some(self.command_target(command));
        let label = command.label();
        self.record_event(format!("send {label}"));
    }

    pub fn apply_command_finished(&mut self, command: &UiCommand, result: Result<(), String>) {
        self.command_in_flight = None;
        let target = self.command_target(command);
        let failed_target = self.restart_wait.as_ref().map(|wait| wait.target.clone());
        let ok = result.is_ok();
        let message = result.as_ref().err().cloned();
        if !ok && failed_target.as_deref() == Some(target.as_str()) {
            self.restart_wait = None;
        }
        self.last_command = Some(CommandSummary {
            target: target.clone(),
            ok,
            message,
        });
        self.preview_stop_command_finished(command, &result);
        self.overlay_command_finished(command, &result);
        let profile_handled = self.profile_command_finished(command, &result);
        if profile_handled {
            return;
        }
        let recall_handled =
            self.card_recall_command_finished(command, result.clone(), self.clock_ms);
        if recall_handled {
            return;
        }
        if self
            .card_command_pending
            .as_ref()
            .is_some_and(|pending| pending.command == *command)
        {
            let _ = self.card_command_finished(command, result, self.clock_ms);
            return;
        }
        let check_handled =
            self.camera_check_command_finished(command, result.clone(), self.clock_ms);
        if check_handled {
            return;
        }
        match result {
            Ok(()) => {
                self.error = None;
                self.last_event = format!("{} ok", command.label());
                let label = command.label();
                self.record_event(format!("ok {label}"));
                if let UiCommand::Act { action, .. } = command
                    && action == "sleep.background.upload"
                {
                    self.pending_effects.push(Effect::Command(UiCommand::Set {
                        path: "sleep.background".into(),
                        value: serde_json::json!("image"),
                    }));
                }
                if self.undo_in_flight {
                    self.undo_in_flight = false;
                    self.settings_undo = None;
                    self.pending_undo = None;
                } else if let UiCommand::Set { path, value } = command
                    && let Some(pending) = self.pending_undo.take()
                    && &pending.path == path
                    && &pending.previous != value
                {
                    self.settings_undo = Some(UndoChange {
                        path: pending.path,
                        label: pending.label,
                        previous: pending.previous,
                    });
                }
            }
            Err(message) => {
                self.error = Some(format!("{} failed: {message}", command.label()));
                self.last_event = format!("{} failed", command.label());
                let label = command.label();
                self.record_event(format!("failed {label}: {message}"));
                self.pending_undo = None;
                self.undo_in_flight = false;
            }
        }
    }

    pub fn request_preview_stop(&mut self, after: Option<UiCommand>) -> Vec<Effect> {
        if self.preview_stop_plan.is_some() {
            if let Some(command) = after
                && let Some(plan) = self.preview_stop_plan.as_mut()
            {
                plan.after = Some(command);
            }
            return vec![Effect::Redraw];
        }
        if self.preview.is_active()
            && let Some(mode) = self.tracking_mode_for_stop()
            && mode != "static"
            && self.field("tracking.mode").is_some()
            && self.field_disable_reason("tracking.mode").is_none()
        {
            self.error = None;
            self.last_event = format!("pausing tracking mode {mode} before stopping preview");
            self.preview_stop_plan = Some(PreviewStopPlan {
                original_tracking: mode,
                stage: PreviewStopStage::PausingTracking,
                after,
            });
            return vec![
                Effect::Command(UiCommand::Set {
                    path: "tracking.mode".into(),
                    value: json!("static"),
                }),
                Effect::Redraw,
            ];
        }
        let mut effects = vec![Effect::PreviewStop];
        if let Some(command) = after {
            effects.push(Effect::Command(command));
        }
        effects.push(Effect::Redraw);
        effects
    }

    pub fn preview_stop_pending(&self) -> bool {
        self.preview_stop_plan.is_some()
    }

    fn tracking_mode_for_stop(&self) -> Option<String> {
        self.tracking.clone().or_else(|| {
            self.raw_state
                .as_ref()
                .and_then(|raw| raw.at("tracking.mode"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
    }

    fn preview_stop_command_finished(&mut self, command: &UiCommand, result: &Result<(), String>) {
        let Some(plan) = self.preview_stop_plan.clone() else {
            return;
        };
        let UiCommand::Set { path, value } = command else {
            return;
        };
        if path != "tracking.mode" {
            return;
        }
        match plan.stage {
            PreviewStopStage::PausingTracking => {
                if value != &json!("static") {
                    return;
                }
                self.pending_effects.push(Effect::PreviewStop);
                if result.is_ok()
                    && plan.after.is_none()
                    && self.field("tracking.mode").is_some()
                    && self.field_disable_reason("tracking.mode").is_none()
                {
                    self.preview_stop_plan = Some(PreviewStopPlan {
                        original_tracking: plan.original_tracking.clone(),
                        stage: PreviewStopStage::RestoringTracking,
                        after: None,
                    });
                    self.pending_effects.push(Effect::Command(UiCommand::Set {
                        path: "tracking.mode".into(),
                        value: json!(plan.original_tracking),
                    }));
                } else {
                    self.preview_stop_plan = None;
                    if let Some(after) = plan.after {
                        self.pending_effects.push(Effect::Command(after));
                    }
                }
            }
            PreviewStopStage::RestoringTracking => {
                if value != &json!(plan.original_tracking) {
                    return;
                }
                self.preview_stop_plan = None;
            }
        }
    }

    pub fn apply_command_error(&mut self, command: &UiCommand, message: &str) {
        self.apply_command_finished(command, Err(message.to_string()));
    }

    pub fn field_display(&self, path: &str) -> String {
        self.field(path)
            .map(FieldView::value_text)
            .unwrap_or_else(|| "—".into())
    }

    pub fn on_air_text(&self) -> String {
        if self.on_air {
            let apps = self.on_air_apps.join(", ");
            if apps.is_empty() {
                "On air".into()
            } else {
                format!("On air: {apps}")
            }
        } else {
            "Not streaming".into()
        }
    }

    pub fn pending_text(&self) -> String {
        if self.pending.is_empty() {
            "No pending writes".into()
        } else {
            format!(
                "Pending: {}",
                self.pending.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        }
    }

    pub fn unread_text(&self) -> String {
        if self.unread.is_empty() {
            "No unread leaves".into()
        } else {
            format!(
                "Unread: {}",
                self.unread.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connection == ConnectionState::Connected
    }

    pub fn gimbal_range(&self) -> Option<GimbalRange> {
        let action = self.action("gimbal.move")?;
        let pan = action.params.get("pan")?;
        let tilt = action.params.get("tilt")?;
        let turn = self.action("gimbal.turn");
        let turn_params = turn.map(|a| &a.params);
        Some(GimbalRange {
            pan_min: pan.min? as f32,
            pan_max: pan.max? as f32,
            tilt_min: tilt.min? as f32,
            tilt_max: tilt.max? as f32,
            turn_pan: turn_params
                .and_then(|p| p.get("pan_speed"))
                .and_then(|p| p.min.zip(p.max))
                .map(|(a, b)| (a as f32, b as f32)),
            turn_tilt: turn_params
                .and_then(|p| p.get("tilt_speed"))
                .and_then(|p| p.min.zip(p.max))
                .map(|(a, b)| (a as f32, b as f32)),
        })
    }
}
