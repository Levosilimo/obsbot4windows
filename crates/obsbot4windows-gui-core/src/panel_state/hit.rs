use super::*;

impl State {
    pub fn apply_panel_hit(&mut self, hit: Hit) -> Vec<Effect> {
        if !matches!(
            hit,
            Hit::ModalConfirm
                | Hit::ModalCancel
                | Hit::ModalField(_)
                | Hit::ModalChoice(_, _)
                | Hit::ModalStep(_, _)
                | Hit::ModalClearField(_)
                | Hit::Nav(_)
                | Hit::NavGroupToggle(_)
                | Hit::PreviewDockToggle
        ) && let Some(reason) = self.hit_disabled_reason(hit)
        {
            return self.fail_local(reason);
        }
        match hit {
            Hit::Nav(index) => {
                if index < self.panels.len() && index != self.panel_index {
                    self.panel_index = index;
                    self.scroll = 0.0;
                    self.scroll_max = 0.0;
                    self.settings_search_focus = false;
                    if let Some(panel) = self.panels.get(index) {
                        self.collapsed_nav_groups.remove(panel.group);
                    }
                    self.refresh_panel_lists();
                }
                vec![Effect::Redraw]
            }
            Hit::PreviewDockToggle => {
                self.preview_dock_collapsed = !self.preview_dock_collapsed;
                self.last_event = if self.preview_dock_collapsed {
                    "preview dock hidden".into()
                } else {
                    "preview dock shown".into()
                };
                vec![Effect::Redraw]
            }
            Hit::NavGroupToggle(index) => {
                if let Some(group) = crate::panels::NAV_GROUPS.get(index)
                    && !self.collapsed_nav_groups.remove(group.id)
                {
                    self.collapsed_nav_groups.insert(group.id.to_string());
                }
                vec![Effect::Redraw]
            }
            Hit::OverviewReset => self.submit_action("factory_reset"),
            Hit::FieldToggle(index) => self.toggle_field(index),
            Hit::FieldChoice(index, option) => self.choose_field(index, option),
            Hit::FieldStep(index, direction) => self.step_field(index, direction),
            Hit::FieldEdit(index) => {
                let Some(path) = self.current_setting_path(index).map(str::to_string) else {
                    return vec![Effect::Redraw];
                };
                self.open_setting_editor(&path)
            }
            Hit::FieldApply(index) => self.apply_field(index),
            Hit::FieldClear(index) => self.clear_field(index),
            Hit::ActionRun(index) => self.run_action_index(index),
            Hit::ActionChoice(index, param, option) => {
                self.choose_action_param(index, param, option)
            }
            Hit::ActionParamEdit(index, param) => {
                let Some(name) = self.current_action_name(index).map(str::to_string) else {
                    return vec![Effect::Redraw];
                };
                let Some((param_name, _)) = self.panel_action_param(index, param) else {
                    return vec![Effect::Redraw];
                };
                self.open_param_editor(&name, &param_name)
            }
            Hit::ActionParamStep(index, param, direction) => {
                self.step_action_param(index, param, direction)
            }
            Hit::ActionParamClear(index, param) => self.clear_action_param(index, param),
            Hit::DiagnosticsExportProfile => {
                self.last_event = "export profile requested".into();
                vec![Effect::ExportProfile, Effect::Redraw]
            }
            Hit::DiagnosticsImportProfile => {
                self.last_event = "import profile requested".into();
                vec![Effect::ImportProfile, Effect::Redraw]
            }
            Hit::DiagnosticsRunCheck => {
                if let Some(reason) = self.camera_check_gate() {
                    return self.fail_local(reason);
                }
                if let Some(index) = self
                    .panels
                    .iter()
                    .position(|panel| panel.id == "diagnostics")
                    && index != self.panel_index
                {
                    self.panel_index = index;
                    self.scroll = 0.0;
                    self.scroll_max = 0.0;
                    self.settings_search_focus = false;
                    self.refresh_panel_lists();
                }
                let pose = self.current_pose_text();
                let tracking = self.current_tracking_label();
                let mut details = vec![
                    format!("Starting pose: {pose}"),
                    format!("Starting tracking mode: {tracking}"),
                    "The gimbal moves to center, stops, and returns to the starting pose.".into(),
                    "Preview starts briefly, then stops. No persistent settings are changed."
                        .into(),
                ];
                if self.asleep {
                    details
                        .push("Camera is asleep and stays asleep; gimbal checks may fail.".into());
                }
                if !self.on_air_apps.is_empty() {
                    details.push(format!(
                        "Another app is streaming the camera: {}",
                        self.on_air_apps.join(", ")
                    ));
                }
                self.focus_restore = self.focus;
                self.focus = Some(Hit::ModalConfirm);
                self.focus_visible = true;
                self.modal = Some(ModalState::Confirm {
                    title: "Camera check".into(),
                    message: "Run the guided camera self-check?".into(),
                    details,
                    confirm_label: "Run check".into(),
                    danger: false,
                    action: String::new(),
                    params: Value::Null,
                    undo: None,
                    camera_check: true,
                });
                vec![Effect::Redraw]
            }
            Hit::DiagnosticsCancelCheck => {
                let now = self.clock_ms;
                self.cancel_camera_check(now)
            }
            Hit::DiagnosticsCopyCheckReport => {
                let Some(report) = self.camera_check_report() else {
                    return self.fail_local("no camera check report".into());
                };
                let text = report.to_text();
                self.last_event = "copied camera check report".into();
                vec![Effect::CopyText(text), Effect::Redraw]
            }
            Hit::ProfileApply => {
                if let Some(import) = self.profile_modal_mut() {
                    import.phase = crate::profile::ImportPhase::Applying;
                }
                self.profile_advance_import()
            }
            Hit::ProfileExportCurrent => self.profile_change_export_current(),
            Hit::ProfileRestartApply => {
                if let Some(import) = self.profile_modal_mut() {
                    import.confirmed_index = Some(import.index);
                    import.phase = crate::profile::ImportPhase::Applying;
                }
                self.profile_advance_import()
            }
            Hit::ProfileRestartSkip => {
                if let Some(import) = self.profile_modal_mut() {
                    if import.index < import.results.len() {
                        import.results[import.index] = crate::profile::ChangeStatus::Skipped(
                            "skipped restarting setting".into(),
                        );
                    }
                    import.index += 1;
                    import.phase = crate::profile::ImportPhase::Applying;
                }
                self.profile_advance_import()
            }
            Hit::ProfileCancel => {
                self.modal = None;
                self.restore_focus();
                vec![Effect::Redraw]
            }
            Hit::ModalConfirm => self.confirm_modal(),
            Hit::ModalCancel => self.cancel_modal(),
            Hit::SettingsSearch => {
                self.settings_search_focus = true;
                self.focus = Some(Hit::SettingsSearch);
                self.focus_visible = true;
                self.last_event = "search settings".into();
                vec![Effect::Redraw]
            }
            Hit::SettingsScopeCommon => {
                self.settings_scope_all = false;
                self.last_event = "scope: common".into();
                vec![Effect::Redraw]
            }
            Hit::SettingsScopeAll => {
                self.settings_scope_all = true;
                self.last_event = "scope: all".into();
                vec![Effect::Redraw]
            }
            Hit::SettingsModifiedOnly => {
                self.settings_modified_only = !self.settings_modified_only;
                self.last_event = if self.settings_modified_only {
                    "filter: modified only".into()
                } else {
                    "filter: all values".into()
                };
                vec![Effect::Redraw]
            }
            Hit::SettingsClear => {
                self.settings_query.clear();
                self.settings_scope_all = false;
                self.settings_modified_only = false;
                self.settings_search_focus = false;
                self.last_event = "filters cleared".into();
                vec![Effect::Redraw]
            }
            Hit::SectionToggle(section_index) => {
                let Some(panel) = self.panel().cloned() else {
                    return vec![Effect::Redraw];
                };
                let Some(label) = crate::filter::section_label_at(self, &panel, section_index)
                else {
                    return vec![Effect::Redraw];
                };
                let key = crate::filter::section_key(&panel.id, label);
                if !self.collapsed_sections.remove(&key) {
                    self.collapsed_sections.insert(key);
                }
                vec![Effect::Redraw]
            }
            Hit::DirtyFocus(index) => {
                let Some(panel) = self.panel().cloned() else {
                    return vec![Effect::Redraw];
                };
                let Some(entry) = crate::filter::panel_dirty(self, &panel).get(index).cloned()
                else {
                    return vec![Effect::Redraw];
                };
                self.settings_query.clear();
                self.settings_modified_only = false;
                if !self.settings_scope_all && !crate::filter::common_setting(&panel, &entry.path) {
                    self.settings_scope_all = true;
                }
                self.settings_search_focus = false;
                self.focus_path = Some(entry.path.clone());
                self.last_event = format!("focus {}", entry.path);
                vec![Effect::Redraw]
            }
            Hit::DirtyReset(index) => {
                let Some(panel) = self.panel().cloned() else {
                    return vec![Effect::Redraw];
                };
                let Some(entry) = crate::filter::panel_dirty(self, &panel).get(index).cloned()
                else {
                    return vec![Effect::Redraw];
                };
                self.field_drafts.remove(&entry.path);
                if entry.path == "image.brightness" {
                    self.brightness_draft = None;
                }
                if entry.path == "exposure.time" {
                    self.exposure_draft = None;
                }
                self.last_event = format!("reset draft {}", entry.path);
                vec![Effect::Redraw]
            }
            Hit::UndoLastChange => {
                if let Some(reason) = self.undo_reason().or_else(|| {
                    self.settings_undo
                        .is_none()
                        .then(|| "no change to undo".into())
                }) {
                    return self.fail_local(reason);
                }
                let Some(undo) = self.undo_change().cloned() else {
                    return vec![Effect::Redraw];
                };
                let previous = format_json_value(&undo.previous);
                let current = self.field_display(&undo.path);
                self.focus_restore = self.focus;
                self.focus = Some(Hit::ModalConfirm);
                self.focus_visible = true;
                self.modal = Some(ModalState::Confirm {
                    title: "Undo last change".into(),
                    message: format!("Set {} back to {previous}?", undo.label),
                    details: vec![format!("Current value: {current}")],
                    confirm_label: "Undo".into(),
                    danger: false,
                    action: String::new(),
                    params: Value::Null,
                    undo: Some((undo.path, undo.previous)),
                    camera_check: false,
                });
                vec![Effect::Redraw]
            }
            Hit::ModalField(index) => {
                if let Some(ModalState::Editor(editor)) = self.modal.as_mut()
                    && index < editor.fields.len()
                {
                    editor.focus = index;
                    editor.scroll_focus = Some(index);
                    let end = editor.fields[index].text.chars().count();
                    editor.fields[index].caret = end;
                    self.focus = Some(Hit::ModalField(index));
                    self.focus_visible = true;
                }
                vec![Effect::Redraw]
            }
            Hit::ModalChoice(index, option) => self.modal_choice(index, option),
            Hit::ModalStep(index, direction) => self.modal_step(index, direction),
            Hit::ModalClearField(index) => self.modal_clear_field(index),
            Hit::CardSaveCurrent(_)
            | Hit::CardRecall(_, _)
            | Hit::CardRename(_, _)
            | Hit::CardDelete(_, _)
            | Hit::CardSetMode(_, _)
            | Hit::CardThumbnail(_, _)
            | Hit::CardClearThumbnails => self.activate_card_hit(hit),
            Hit::CardAdvancedToggle => {
                let Some(panel) = self.panel().cloned() else {
                    return vec![Effect::Redraw];
                };
                let key = crate::filter::section_key(&panel.id, "Advanced");
                if !self.collapsed_sections.remove(&key) {
                    self.collapsed_sections.insert(key);
                }
                vec![Effect::Redraw]
            }
            _ => vec![Effect::Redraw],
        }
    }
}
