use super::*;

impl State {
    fn preview_format_effect(&mut self, key: String) -> Vec<Effect> {
        self.last_event = if key.is_empty() {
            "preview format automatic".into()
        } else {
            let label = self
                .preview
                .formats
                .iter()
                .find(|format| format.key() == key)
                .map(crate::preview::PreviewFormatData::line)
                .unwrap_or_else(|| key.clone());
            format!("preview format {label}")
        };
        vec![Effect::PreviewSetFormat { key }, Effect::Redraw]
    }

    fn open_preview_format_menu(&mut self) -> Vec<Effect> {
        let presets = self.preview.marked_format_presets();
        if presets.is_empty() {
            return self.fail_local("preview formats unavailable".into());
        }
        let rect = self
            .hits
            .iter()
            .rev()
            .find(|(hit, _)| *hit == Hit::PreviewFormatMenu)
            .map(|(_, rect)| *rect)
            .or_else(|| {
                self.a11y_hits
                    .iter()
                    .rev()
                    .find(|(hit, _, _)| *hit == Hit::PreviewFormatMenu)
                    .map(|(_, rect, _)| *rect)
            })
            .unwrap_or(RectF::new(0.0, 0.0, 1.0, 1.0));
        let entries: Vec<ContextEntry> = presets
            .into_iter()
            .enumerate()
            .map(|(index, preset)| ContextEntry {
                label: preset.label,
                hit: Hit::PreviewFormatPreset(index),
            })
            .collect();
        self.context_menu = Some(ContextMenuState {
            target: Hit::PreviewFormatMenu,
            x: rect.x,
            y: rect.y + rect.h + 4.0,
            entries,
        });
        self.focus = Some(Hit::ContextMenuItem(0));
        self.focus_visible = true;
        vec![Effect::Redraw]
    }

    pub(super) fn apply_hit(&mut self, hit: Hit) -> Vec<Effect> {
        if hit != Hit::Theme
            && hit != Hit::OpenPreview
            && hit != Hit::OpenGimbal
            && let Some(reason) = self.hit_disabled_reason(hit)
        {
            return self.fail_local(reason);
        }
        if matches!(
            hit,
            Hit::Nav(_)
                | Hit::NavGroupToggle(_)
                | Hit::PreviewDockToggle
                | Hit::OverviewReset
                | Hit::FieldToggle(_)
                | Hit::FieldChoice(_, _)
                | Hit::FieldStep(_, _)
                | Hit::FieldEdit(_)
                | Hit::FieldApply(_)
                | Hit::FieldClear(_)
                | Hit::ActionRun(_)
                | Hit::ActionChoice(_, _, _)
                | Hit::ActionParamEdit(_, _)
                | Hit::ActionParamStep(_, _, _)
                | Hit::ActionParamClear(_, _)
                | Hit::ModalConfirm
                | Hit::ModalCancel
                | Hit::ModalField(_)
                | Hit::SettingsSearch
                | Hit::SettingsScopeCommon
                | Hit::SettingsScopeAll
                | Hit::SettingsModifiedOnly
                | Hit::SettingsClear
                | Hit::SectionToggle(_)
                | Hit::DirtyFocus(_)
                | Hit::DirtyReset(_)
                | Hit::UndoLastChange
                | Hit::DiagnosticsExportProfile
                | Hit::DiagnosticsImportProfile
                | Hit::DiagnosticsRunCheck
                | Hit::DiagnosticsCancelCheck
                | Hit::DiagnosticsCopyCheckReport
                | Hit::ProfileApply
                | Hit::ProfileExportCurrent
                | Hit::ProfileRestartApply
                | Hit::ProfileRestartSkip
                | Hit::ProfileCancel
                | Hit::CardSaveCurrent(_)
                | Hit::CardRecall(_, _)
                | Hit::CardRename(_, _)
                | Hit::CardDelete(_, _)
                | Hit::CardSetMode(_, _)
                | Hit::CardThumbnail(_, _)
                | Hit::CardClearThumbnails
                | Hit::CardAdvancedToggle
        ) {
            return self.apply_panel_hit(hit);
        }
        match hit {
            Hit::ContextMenuItem(_) => return vec![Effect::Redraw],
            Hit::BrightnessSlider | Hit::GimbalPad => {
                self.focus = Some(hit);
                self.focus_visible = true;
                return vec![Effect::Redraw];
            }
            Hit::Theme => {
                self.dark = !self.dark;
                return vec![Effect::ThemeChanged(self.dark), Effect::Redraw];
            }
            Hit::PreviewPauseInactiveToggle => {
                self.pause_preview_inactive = !self.pause_preview_inactive;
                self.last_event = if self.pause_preview_inactive {
                    "pause preview while window is inactive on".into()
                } else {
                    "pause preview while window is inactive off".into()
                };
                self.record_event(self.last_event.clone());
                return vec![Effect::PreferencesChanged, Effect::Redraw];
            }
            Hit::CompactToggle => {
                self.compact_mode = !self.compact_mode;
                self.last_event = if self.compact_mode {
                    "compact window on".into()
                } else {
                    "compact window off".into()
                };
                self.record_event(self.last_event.clone());
                return vec![
                    Effect::CompactModeChanged(self.compact_mode),
                    Effect::PreferencesChanged,
                    Effect::Redraw,
                ];
            }
            Hit::Sleep => {
                let action = if self.asleep { "wake" } else { "sleep" };
                let effects = self.action_command(action, json!({}));
                if action == "sleep"
                    && self.preview.is_active()
                    && let Some(Effect::Command(command)) = effects
                        .iter()
                        .find(|effect| matches!(effect, Effect::Command(_)))
                        .cloned()
                {
                    return self.request_preview_stop(Some(command));
                }
                return effects;
            }
            Hit::StopTracking => {
                return self.command_effect(UiCommand::Set {
                    path: "tracking.mode".into(),
                    value: json!("static"),
                });
            }
            Hit::TrackingMode(index) => {
                let Some(mode) = self.tracking_modes.get(index).cloned() else {
                    return vec![Effect::Redraw];
                };
                if self.tracking.as_deref() == Some(mode.as_str()) {
                    self.last_event = format!("tracking.mode already {mode}");
                    return vec![Effect::Redraw];
                }
                return self.command_effect(UiCommand::Set {
                    path: "tracking.mode".into(),
                    value: json!(mode),
                });
            }
            Hit::Center => {
                return self.action_command("gimbal.move", json!({"pan": 0, "tilt": 0}));
            }
            Hit::GimbalStop => {
                return self.action_command("gimbal.stop", json!({}));
            }
            Hit::JogToggle => {
                self.jog_mode = !self.jog_mode;
                self.last_event = if self.jog_mode {
                    "jog mode on: drag to turn".into()
                } else {
                    "jog mode off: drag to move".into()
                };
            }
            Hit::ApplyBrightness => {
                let Some(value) = self.brightness_value() else {
                    return self.fail_local("brightness value unavailable".into());
                };
                if !self.brightness_dirty() {
                    return vec![Effect::Redraw];
                }
                return self.command_effect(UiCommand::Set {
                    path: "image.brightness".into(),
                    value: number(value),
                });
            }
            Hit::FrameRate(fps) => {
                if self
                    .field("image.frame_rate")
                    .and_then(FieldView::number)
                    .is_some_and(|current| (current - f64::from(fps)).abs() < 1e-9)
                {
                    self.last_event = format!("image.frame_rate already {fps}");
                    return vec![Effect::Redraw];
                }
                return self.command_effect(UiCommand::Set {
                    path: "image.frame_rate".into(),
                    value: number(f64::from(fps)),
                });
            }
            Hit::AutoZoom => {
                let Some(current) = self.field("framing.auto_zoom").and_then(FieldView::boolean)
                else {
                    return self.fail_local("auto zoom value unavailable".into());
                };
                return self.command_effect(UiCommand::Set {
                    path: "framing.auto_zoom".into(),
                    value: json!(!current),
                });
            }
            Hit::ExposureMinus | Hit::ExposurePlus => {
                let Some(field) = self.field("exposure.time") else {
                    return self.fail_local("exposure field unavailable".into());
                };
                let (min, max, step) = number_range(field);
                let Some(current) = self.exposure_value() else {
                    return self.fail_local("exposure value unavailable".into());
                };
                let delta = if hit == Hit::ExposureMinus {
                    -step
                } else {
                    step
                };
                let next = snap(current + delta, min, max, step);
                self.exposure_draft = Some(next);
                self.last_event = format!("exposure draft {next} µs");
            }
            Hit::ApplyExposure => {
                let Some(value) = self.exposure_value() else {
                    return self.fail_local("exposure value unavailable".into());
                };
                if !self.exposure_dirty() {
                    return vec![Effect::Redraw];
                }
                return self.command_effect(UiCommand::Set {
                    path: "exposure.time".into(),
                    value: number(value),
                });
            }
            Hit::Refresh => {
                return self.command_effect(UiCommand::GetState);
            }
            Hit::OpenPreview => return self.open_panel("preview"),
            Hit::OpenGimbal => return self.open_panel("gimbal"),
            Hit::PreviewStart => {
                let confirmed = self.preview.state == PreviewState::Conflict;
                self.last_event = if confirmed {
                    "starting preview anyway".into()
                } else {
                    "starting preview".into()
                };
                return vec![Effect::PreviewStart { confirmed }, Effect::Redraw];
            }
            Hit::PreviewStop => {
                self.last_event = if self.preview.state.is_blocked() {
                    "clearing preview block".into()
                } else {
                    "stopping preview".into()
                };
                return self.request_preview_stop(None);
            }
            Hit::PreviewSnapshot => {
                self.last_event = "saving preview snapshot".into();
                return vec![Effect::PreviewSnapshot, Effect::Redraw];
            }
            Hit::PreviewFormatMenu => return self.open_preview_format_menu(),
            Hit::PreviewFormatPreset(index) => {
                let Some(preset) = self.preview.format_presets().get(index).cloned() else {
                    return self.fail_local("preview format preset is not available".into());
                };
                return self.preview_format_effect(preset.key);
            }
            Hit::OverlayToggle => return self.overlay_toggle(),
            Hit::OverlaySelect(target) => return self.overlay_select_target(target),
            Hit::OverlayGrip(handle) => {
                self.focus = Some(Hit::OverlayGrip(handle));
                self.focus_visible = true;
                return vec![Effect::Redraw];
            }
            Hit::OverlayApply => return self.overlay_apply(),
            Hit::OverlayReset | Hit::OverlayCancel => return self.overlay_reset(),
            Hit::UpdateCheck => {
                if let Some(reason) = self.update_check_disable_reason() {
                    return self.fail_local(reason);
                }
                self.update_check_started();
                return vec![Effect::CheckForUpdates, Effect::Redraw];
            }
            Hit::UpdateInstall => {
                if let Some(reason) = self.update_install_disable_reason() {
                    return self.fail_local(reason);
                }
                let Some(version) = self.update.available_version().map(str::to_string) else {
                    return self.fail_local("no update available; check for updates first".into());
                };
                self.update_download_started(version);
                return vec![Effect::InstallUpdate, Effect::Redraw];
            }
            Hit::DiagnosticsAutostart => {
                let next = !self.diagnostics.autostart;
                self.last_event = format!("setting Start with Windows to {next}");
                return vec![Effect::SetAutostart(next), Effect::Redraw];
            }
            Hit::DiagnosticsCopyReport => {
                self.last_event = "copied sanitized device report".into();
                let report = crate::support::redacted_device_report(self);
                return vec![Effect::CopyText(report), Effect::Redraw];
            }
            Hit::DiagnosticsCopyLog => {
                self.last_event = "copied redacted log tail".into();
                let log_tail = crate::support::redacted_log_tail(self);
                return vec![Effect::CopyText(log_tail), Effect::Redraw];
            }
            Hit::ExportSupportBundle => {
                self.last_event = "building support bundle".into();
                return vec![Effect::ExportSupportBundle, Effect::Redraw];
            }
            Hit::CopySupportBundlePath => {
                let Some(path) = self.support_bundle_path().map(str::to_string) else {
                    return self.fail_local("no support bundle exported yet".into());
                };
                self.last_event = "copied support bundle path".into();
                return vec![Effect::CopyText(path), Effect::Redraw];
            }
            Hit::DiagnosticsOpenLink(index) => {
                let Some(url) = self.diagnostics.link(index) else {
                    return self.fail_local("project link unavailable".into());
                };
                let url = url.to_string();
                self.last_event = format!("opening {url}");
                return vec![Effect::OpenUrl(url), Effect::Redraw];
            }
            Hit::Nav(_)
            | Hit::NavGroupToggle(_)
            | Hit::OverviewReset
            | Hit::FieldToggle(_)
            | Hit::FieldChoice(_, _)
            | Hit::FieldStep(_, _)
            | Hit::FieldEdit(_)
            | Hit::FieldApply(_)
            | Hit::FieldClear(_)
            | Hit::ActionRun(_)
            | Hit::ActionChoice(_, _, _)
            | Hit::ActionParamEdit(_, _)
            | Hit::ActionParamStep(_, _, _)
            | Hit::ActionParamClear(_, _)
            | Hit::ModalConfirm
            | Hit::ModalCancel
            | Hit::ModalField(_)
            | Hit::SettingsSearch
            | Hit::SettingsScopeCommon
            | Hit::SettingsScopeAll
            | Hit::SettingsModifiedOnly
            | Hit::SettingsClear
            | Hit::SectionToggle(_)
            | Hit::DirtyFocus(_)
            | Hit::DirtyReset(_)
            | Hit::UndoLastChange
            | Hit::DiagnosticsExportProfile
            | Hit::DiagnosticsImportProfile
            | Hit::DiagnosticsRunCheck
            | Hit::DiagnosticsCancelCheck
            | Hit::DiagnosticsCopyCheckReport
            | Hit::ProfileApply
            | Hit::ProfileExportCurrent
            | Hit::ProfileRestartApply
            | Hit::ProfileRestartSkip
            | Hit::ProfileCancel
            | Hit::CardSaveCurrent(_)
            | Hit::CardRecall(_, _)
            | Hit::CardRename(_, _)
            | Hit::CardDelete(_, _)
            | Hit::CardSetMode(_, _)
            | Hit::CardThumbnail(_, _)
            | Hit::CardClearThumbnails
            | Hit::CardAdvancedToggle
            | Hit::PreviewDockToggle
            | Hit::ModalChoice(_, _)
            | Hit::ModalStep(_, _)
            | Hit::ModalClearField(_) => return self.apply_panel_hit(hit),
        }
        vec![Effect::Redraw]
    }

    fn open_panel(&mut self, id: &str) -> Vec<Effect> {
        if let Some(index) = self.panels.iter().position(|panel| panel.id == id)
            && index != self.panel_index
        {
            return self.apply_panel_hit(Hit::Nav(index));
        }
        vec![Effect::Redraw]
    }

    pub(super) fn action_command(&mut self, action: &str, params: Value) -> Vec<Effect> {
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        if self.action(action).is_none() {
            return self.fail_local(format!("{action} is not supported by this camera"));
        }
        self.command_effect(UiCommand::Act {
            action: action.into(),
            params,
        })
    }

    pub fn command_effect(&mut self, command: UiCommand) -> Vec<Effect> {
        self.error = None;
        self.last_event = format!("sending {}", command.label());
        if let Some((target, label)) = self.restart_target(&command) {
            let second = self.restart_remaining_ms().unwrap_or(RESTART_EXPECTED_MS) / 1000;
            self.restart_wait = Some(RestartWait {
                started_ms: self.clock_ms,
                target,
                label,
                saw_unavailable: false,
                display_second: second,
            });
        }
        if !self.undo_in_flight {
            self.pending_undo = None;
            if let UiCommand::Set { path, .. } = &command
                && let Some(previous) = self
                    .raw_state
                    .as_ref()
                    .and_then(|state| state.at(path))
                    .cloned()
            {
                let label = self
                    .field(path)
                    .map(|field| field.label.clone())
                    .unwrap_or_else(|| path.clone());
                self.pending_undo = Some(PendingUndo {
                    path: path.clone(),
                    label,
                    previous,
                });
            }
        }
        vec![Effect::Command(command), Effect::Redraw]
    }
}
