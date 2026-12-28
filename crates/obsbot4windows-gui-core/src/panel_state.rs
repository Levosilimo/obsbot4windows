use crate::binding::{FieldKind, FieldView, format_json_value};
use crate::editor::ModalState;
use crate::model::{Effect, Hit, State, UiCommand};
use obsbot_proto::values::number;
use serde_json::Value;
use std::collections::BTreeMap;

impl State {
    fn current_pose_text(&self) -> String {
        match (self.pan, self.tilt) {
            (Some(pan), Some(tilt)) => format!("pan {pan:.1}° tilt {tilt:.1}°"),
            _ => "unknown".into(),
        }
    }

    fn current_tracking_label(&self) -> String {
        self.tracking.clone().unwrap_or_else(|| "unknown".into())
    }

    pub fn panel(&self) -> Option<&crate::panels::PanelData> {
        self.panels.get(self.panel_index)
    }

    pub fn current_setting_path(&self, index: usize) -> Option<&str> {
        self.panel_setting_paths.get(index).map(String::as_str)
    }

    pub fn current_action_name(&self, index: usize) -> Option<&str> {
        self.panel_action_names.get(index).map(String::as_str)
    }

    pub fn panel_pair(&self, index: usize) -> Option<(&str, &str)> {
        let path = self.current_setting_path(index)?;
        let action = self.current_action_name(index)?;
        Some((path, action))
    }

    pub fn panel_action_param(
        &self,
        action_index: usize,
        param_index: usize,
    ) -> Option<(String, crate::binding::ParamView)> {
        let action = self.current_action_name(action_index)?;
        let view = self.action(action)?;
        view.params
            .iter()
            .nth(param_index)
            .map(|(name, param)| (name.clone(), param.clone()))
    }

    pub fn field_draft(&self, path: &str) -> Option<&Value> {
        self.field_drafts.get(path)
    }

    pub fn action_draft(&self, action: &str, param: &str) -> Option<&Value> {
        self.action_drafts
            .get(action)
            .and_then(|draft| draft.get(param))
    }

    pub(crate) fn refresh_panel_lists(&mut self) {
        if self.panel_index >= self.panels.len() {
            self.panel_index = 0;
        }
        let paths = self
            .panel()
            .map(|panel| panel.settings.clone())
            .unwrap_or_default();
        let actions = self
            .panel()
            .map(|panel| panel.actions.clone())
            .unwrap_or_default();
        self.panel_setting_paths = paths;
        self.panel_action_names = actions;
    }

    pub(crate) fn drop_stale_drafts(&mut self) {
        let fields = self.raw_state.clone();
        self.field_drafts.retain(|path, draft| {
            for field in self.fields.values() {
                if &field.path == path {
                    let actual = fields.as_ref().and_then(|state| state.at(path));
                    return actual.is_none_or(|value| !obsbot_proto::values::same(value, draft));
                }
            }
            false
        });
        self.action_drafts.retain(|action, params| {
            let Some(view) = self.actions.get(action) else {
                return false;
            };
            params.retain(|name, _| view.params.contains_key(name));
            !params.is_empty()
        });
    }

    pub(crate) fn panel_hit_disable_reason(&self, hit: Hit) -> Option<String> {
        match hit {
            Hit::OverviewReset => self.action_disable_reason("factory_reset").or_else(|| {
                self.action("factory_reset")
                    .is_none()
                    .then(|| "factory_reset is not supported by this camera".into())
            }),
            Hit::FieldToggle(index) => {
                let path = self.current_setting_path(index)?;
                self.field_disable_reason(path)
            }
            Hit::FieldChoice(index, option) => {
                let path = self.current_setting_path(index)?;
                let field = self.field(path)?;
                if let Some(reason) = self.field_disable_reason(path) {
                    return Some(reason);
                }
                let values = field.allowed_values();
                if values.get(option).is_none() {
                    return Some("value not writable".into());
                }
                None
            }
            Hit::FieldStep(index, _) => {
                let path = self.current_setting_path(index)?;
                self.field_disable_reason(path)
            }
            Hit::FieldEdit(index) => {
                let path = self.current_setting_path(index)?;
                let field = self.field(path)?;
                if !field.has_value_editor() {
                    return Some("this value is selected directly".into());
                }
                self.field_disable_reason(path)
            }
            Hit::FieldApply(index) => {
                let path = self.current_setting_path(index)?;
                let field = self.field(path)?;
                if let Some(reason) = self.field_disable_reason(path) {
                    return Some(reason);
                }
                let Some(draft) = self.field_draft(path) else {
                    return Some("no changes to apply".into());
                };
                let actual = self.raw_state.as_ref().and_then(|state| state.at(path));
                if actual.is_some_and(|value| obsbot_proto::values::same(value, draft)) {
                    return Some("no changes to apply".into());
                }
                if field
                    .pending
                    .as_ref()
                    .is_some_and(|pending| obsbot_proto::values::same(pending, draft))
                {
                    return Some(format!("{path} pending (waiting for readback)"));
                }
                None
            }
            Hit::FieldClear(index) => {
                let path = self.current_setting_path(index)?;
                let field = self.field(path)?;
                if let Some(reason) = self.field_disable_reason(path) {
                    return Some(reason);
                }
                if !(field.nullable || field.writable_null) {
                    return Some("this value cannot be cleared".into());
                }
                if matches!(field.value, crate::binding::FieldValue::Null) {
                    return Some("already not set".into());
                }
                None
            }
            Hit::ActionRun(index) => {
                let name = self.current_action_name(index)?;
                self.action_disable_reason(name)
            }
            Hit::ActionChoice(index, param, _) => {
                let name = self.current_action_name(index)?;
                let (_, view) = self.panel_action_param(index, param)?;
                let _ = view;
                self.action_disable_reason(name)
            }
            Hit::ActionParamEdit(index, param) => {
                let name = self.current_action_name(index)?;
                let (_, view) = self.panel_action_param(index, param)?;
                if !view.components.is_empty()
                    || matches!(
                        view.kind,
                        FieldKind::Number | FieldKind::String | FieldKind::Bool | FieldKind::Enum
                    )
                {
                    return self.action_disable_reason(name);
                }
                Some("no editor for this parameter".into())
            }
            Hit::ActionParamStep(index, param, _) => {
                let name = self.current_action_name(index)?;
                let (_, view) = self.panel_action_param(index, param)?;
                if view.kind != FieldKind::Number {
                    return Some("not a numeric parameter".into());
                }
                self.action_disable_reason(name)
            }
            Hit::ActionParamClear(index, param) => {
                let name = self.current_action_name(index)?;
                let (param_name, view) = self.panel_action_param(index, param)?;
                if self.action_draft(name, &param_name).is_none() {
                    return Some("no value to clear".into());
                }
                if !(view.optional || view.nullable || view.writable_null) {
                    return Some("this parameter is required".into());
                }
                self.action_disable_reason(name)
            }
            Hit::DirtyReset(index) => {
                let panel = self.panel()?;
                if crate::filter::panel_dirty(self, panel).get(index).is_none() {
                    return Some("no draft to reset".into());
                }
                None
            }
            Hit::UndoLastChange => self
                .undo_reason()
                .or_else(|| (self.settings_undo.is_none()).then(|| "no change to undo".into())),
            Hit::SettingsSearch
            | Hit::SettingsScopeCommon
            | Hit::SettingsScopeAll
            | Hit::SettingsModifiedOnly
            | Hit::SettingsClear
            | Hit::SectionToggle(_)
            | Hit::DirtyFocus(_)
            | Hit::DiagnosticsExportProfile
            | Hit::DiagnosticsImportProfile => None,
            Hit::DiagnosticsRunCheck => self.camera_check_gate(),
            Hit::DiagnosticsCancelCheck => {
                if self.camera_check_active() {
                    None
                } else {
                    Some("no camera check is running".into())
                }
            }
            Hit::DiagnosticsCopyCheckReport => self
                .camera_check_report()
                .is_none()
                .then(|| "no camera check report".into()),
            Hit::ProfileApply => {
                let import = self.profile_modal()?;
                if import.phase != crate::profile::ImportPhase::Preview {
                    return Some("profile is not awaiting apply".into());
                }
                if import.plan.changes.is_empty() {
                    return Some("no changes to apply".into());
                }
                None
            }
            Hit::ProfileExportCurrent => {
                let import = self.profile_modal()?;
                if import.phase != crate::profile::ImportPhase::Preview {
                    return Some("export is available in the preview".into());
                }
                None
            }
            Hit::ProfileRestartApply | Hit::ProfileRestartSkip => {
                let import = self.profile_modal()?;
                if import.phase != crate::profile::ImportPhase::ConfirmRestart {
                    return Some("no restarting setting is awaiting confirmation".into());
                }
                None
            }
            Hit::ProfileCancel => {
                let import = self.profile_modal()?;
                if import.phase == crate::profile::ImportPhase::Applying {
                    return Some("profile import is in progress".into());
                }
                None
            }
            Hit::CardSaveCurrent(_)
            | Hit::CardRecall(_, _)
            | Hit::CardRename(_, _)
            | Hit::CardDelete(_, _)
            | Hit::CardSetMode(_, _)
            | Hit::CardThumbnail(_, _)
            | Hit::CardClearThumbnails => self.card_hit_disable_reason(hit),
            Hit::CardAdvancedToggle => None,
            _ => None,
        }
    }

    pub fn apply_panel_hit(&mut self, hit: Hit) -> Vec<Effect> {
        if !matches!(
            hit,
            Hit::ModalConfirm | Hit::ModalCancel | Hit::ModalField(_) | Hit::Nav(_)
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
                    self.refresh_panel_lists();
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
                    let end = editor.fields[index].text.chars().count();
                    editor.fields[index].caret = end;
                    self.focus = Some(Hit::ModalField(index));
                    self.focus_visible = true;
                }
                vec![Effect::Redraw]
            }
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

    fn toggle_field(&mut self, index: usize) -> Vec<Effect> {
        let Some(path) = self.current_setting_path(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        let Some(field) = self.field(&path).cloned() else {
            return vec![Effect::Redraw];
        };
        let Some(current) = field.boolean() else {
            return self.fail_local(format!("{} is not a boolean", field.label));
        };
        let next = !current;
        let allowed = field.allowed_values();
        let token = if next { "true" } else { "false" };
        if !allowed.is_empty() && !allowed.iter().any(|value| value == token) {
            return self.fail_local(format!("{} cannot be set to {next}", field.label));
        }
        self.command_effect(UiCommand::Set {
            path,
            value: Value::Bool(next),
        })
    }

    fn choose_field(&mut self, index: usize, option: usize) -> Vec<Effect> {
        let Some(path) = self.current_setting_path(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        let Some(field) = self.field(&path).cloned() else {
            return vec![Effect::Redraw];
        };
        let Some(value) = field.allowed_values().get(option).cloned() else {
            return vec![Effect::Redraw];
        };
        if field.kind == FieldKind::Bool {
            let wanted = value == "true";
            if field.boolean() == Some(wanted) {
                self.last_event = format!("{path} already {value}");
                return vec![Effect::Redraw];
            }
            return self.command_effect(UiCommand::Set {
                path,
                value: Value::Bool(wanted),
            });
        }
        if field.text_value() == Some(value.as_str()) {
            self.last_event = format!("{path} already {value}");
            return vec![Effect::Redraw];
        }
        self.command_effect(UiCommand::Set {
            path,
            value: Value::String(value),
        })
    }

    fn step_field(&mut self, index: usize, direction: i8) -> Vec<Effect> {
        let Some(path) = self.current_setting_path(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        let Some(field) = self.field(&path).cloned() else {
            return vec![Effect::Redraw];
        };
        let current = self
            .field_draft(&path)
            .and_then(Value::as_f64)
            .or_else(|| field.number())
            .unwrap_or_else(|| field.min.unwrap_or(0.0));
        let next = stepped_value(
            current,
            direction,
            field.min,
            field.max,
            field.step,
            field.precision,
        );
        let actual = self.field(&path).and_then(FieldView::number);
        if actual.is_some_and(|actual| (actual - next).abs() < 1e-9) {
            self.field_drafts.remove(&path);
        } else {
            self.field_drafts.insert(path.clone(), number(next));
        }
        self.last_event = format!("{path} draft {next}");
        vec![Effect::Redraw]
    }

    fn apply_field(&mut self, index: usize) -> Vec<Effect> {
        let Some(path) = self.current_setting_path(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        let Some(field) = self.field(&path).cloned() else {
            return vec![Effect::Redraw];
        };
        let Some(draft) = self.field_draft(&path).cloned() else {
            return vec![Effect::Redraw];
        };
        let value = match crate::editor::parse_setting_draft(&field, &draft) {
            Ok(value) => value,
            Err(message) => return self.fail_local(message),
        };
        self.command_effect(UiCommand::Set { path, value })
    }

    fn clear_field(&mut self, index: usize) -> Vec<Effect> {
        let Some(path) = self.current_setting_path(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        self.field_drafts.insert(path.clone(), Value::Null);
        self.last_event = format!("{path} draft null");
        vec![Effect::Redraw]
    }

    fn run_action_index(&mut self, index: usize) -> Vec<Effect> {
        let Some(name) = self.current_action_name(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        self.submit_action(&name)
    }

    pub fn action_form_drafts(&self, action: &str) -> BTreeMap<String, Value> {
        self.action_drafts.get(action).cloned().unwrap_or_default()
    }

    pub fn submit_action(&mut self, action: &str) -> Vec<Effect> {
        let drafts = self.action_form_drafts(action);
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local(format!("{action} is not supported by this camera"));
        };
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        let mut effective = drafts;
        if view
            .params
            .get("confirm")
            .is_some_and(|param| param.kind == FieldKind::Bool)
            && effective.get("confirm").and_then(Value::as_bool) != Some(true)
        {
            effective.insert("confirm".into(), Value::Bool(true));
        }
        let params = match crate::editor::build_action_params(action, &effective, &view.params) {
            Ok(params) => params,
            Err(message) => return self.fail_local(message),
        };
        self.run_action(action, params, true)
    }

    fn run_action(&mut self, action: &str, params: Value, _allow_confirm: bool) -> Vec<Effect> {
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local(format!("{action} is not supported by this camera"));
        };
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        if view.warning.is_empty() {
            return self.command_effect(UiCommand::Act {
                action: action.to_string(),
                params,
            });
        }
        let details: Vec<String> = view
            .warning
            .iter()
            .map(|warning| match warning.as_str() {
                "restart" => {
                    "The camera restarts and takes tens of seconds to reappear.".to_string()
                }
                "destructive" => "This erases camera settings and presets.".to_string(),
                other => other.to_string(),
            })
            .collect();
        let danger = view.warning.iter().any(|warning| warning == "destructive");
        let message = if let Some(reason) = self.action_disable_reason(action) {
            format!("{} cannot run: {reason}", view.label)
        } else {
            format!("Run {}?", view.label)
        };
        self.focus_restore = self.focus;
        self.focus = Some(Hit::ModalConfirm);
        self.focus_visible = true;
        self.modal = Some(ModalState::Confirm {
            title: view.label.clone(),
            message,
            details,
            confirm_label: if danger {
                "Factory reset".into()
            } else {
                "Continue".into()
            },
            danger,
            action: action.to_string(),
            params,
            undo: None,
            camera_check: false,
        });
        vec![Effect::Redraw]
    }

    fn choose_action_param(&mut self, index: usize, param: usize, option: usize) -> Vec<Effect> {
        let Some(name) = self.current_action_name(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        let Some((param_name, view)) = self.panel_action_param(index, param) else {
            return vec![Effect::Redraw];
        };
        let values = if view.kind == FieldKind::Bool {
            if view.writable_values.is_empty() {
                vec!["true".to_string(), "false".to_string()]
            } else {
                view.writable_values.clone()
            }
        } else if view.writable_values.is_empty() {
            view.values.clone()
        } else {
            view.writable_values.clone()
        };
        let Some(value) = values.get(option).cloned() else {
            return vec![Effect::Redraw];
        };
        let stored = if view.kind == FieldKind::Bool {
            Value::Bool(value == "true")
        } else {
            Value::String(value)
        };
        self.action_drafts
            .entry(name)
            .or_default()
            .insert(param_name, stored);
        vec![Effect::Redraw]
    }

    fn step_action_param(&mut self, index: usize, param: usize, direction: i8) -> Vec<Effect> {
        let Some(name) = self.current_action_name(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        let Some((param_name, view)) = self.panel_action_param(index, param) else {
            return vec![Effect::Redraw];
        };
        let current = self
            .action_draft(&name, &param_name)
            .and_then(Value::as_f64)
            .unwrap_or_else(|| view.min.unwrap_or(0.0));
        let next = stepped_value(
            current,
            direction,
            view.min,
            view.max,
            view.step,
            view.precision,
        );
        self.action_drafts
            .entry(name)
            .or_default()
            .insert(param_name, number(next));
        vec![Effect::Redraw]
    }

    fn clear_action_param(&mut self, index: usize, param: usize) -> Vec<Effect> {
        let Some(name) = self.current_action_name(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        let Some((param_name, _)) = self.panel_action_param(index, param) else {
            return vec![Effect::Redraw];
        };
        if let Some(draft) = self.action_drafts.get_mut(&name) {
            draft.remove(&param_name);
        }
        vec![Effect::Redraw]
    }

    fn confirm_modal(&mut self) -> Vec<Effect> {
        match self.modal.take() {
            Some(ModalState::Confirm {
                action,
                params,
                undo,
                camera_check,
                ..
            }) => {
                self.restore_focus();
                if let Some(effects) = self.confirm_card_plan(&action, &params) {
                    return effects;
                }
                if camera_check {
                    let now = self.clock_ms;
                    self.start_camera_check(now)
                } else if let Some((path, value)) = undo {
                    self.undo_in_flight = true;
                    self.command_effect(UiCommand::Set { path, value })
                } else {
                    self.command_effect(UiCommand::Act { action, params })
                }
            }
            Some(ModalState::Editor(editor)) => {
                self.modal = Some(ModalState::Editor(editor));
                self.editor_commit()
            }
            Some(ModalState::ProfileImport(import)) => {
                self.modal = Some(ModalState::ProfileImport(import));
                vec![Effect::Redraw]
            }
            None => vec![Effect::Redraw],
        }
    }

    fn cancel_modal(&mut self) -> Vec<Effect> {
        self.modal = None;
        self.cancel_card_flows();
        self.restore_focus();
        vec![Effect::Redraw]
    }

    pub fn scroll_by(&mut self, delta: f32) -> Vec<Effect> {
        if self.profile_modal().is_some() {
            let lines = (delta / 24.0).round() as i32;
            if lines != 0 {
                return self.profile_scroll(lines);
            }
            return Vec::new();
        }
        if self.sidebar_scroll_max > 0.0
            && self
                .sidebar_scroll_rect
                .contains(self.pointer.0, self.pointer.1)
        {
            let next = (self.sidebar_scroll + delta).clamp(0.0, self.sidebar_scroll_max);
            if (next - self.sidebar_scroll).abs() > 0.01 {
                self.sidebar_scroll = next;
                return vec![Effect::Redraw];
            }
            return Vec::new();
        }
        let next = (self.scroll + delta).clamp(0.0, self.scroll_max.max(0.0));
        if (next - self.scroll).abs() > 0.01 {
            self.scroll = next;
            vec![Effect::Redraw]
        } else {
            Vec::new()
        }
    }

    pub fn char_input(&mut self, ch: char) -> Vec<Effect> {
        if let Some(ModalState::Editor(editor)) = self.modal.as_mut()
            && self.focus == Some(Hit::ModalField(editor.focus))
            && let Some(field) = editor.focused_mut()
        {
            field.insert_char(ch);
            editor.error = None;
            return vec![Effect::Redraw];
        }
        if self.modal.is_some() || self.context_menu.is_some() {
            return Vec::new();
        }
        if self.settings_search_focus {
            if !ch.is_control() {
                self.settings_query.push(ch);
                return vec![Effect::Redraw];
            }
            return Vec::new();
        }
        if ch == '/' {
            let searchable = self.panel().is_some_and(|panel| {
                panel.kind == crate::panels::PanelKind::Settings
                    && (!panel.settings.is_empty() || !panel.actions.is_empty())
            });
            if !searchable {
                return Vec::new();
            }
            self.settings_search_focus = true;
            self.focus = Some(Hit::SettingsSearch);
            self.focus_visible = true;
            self.last_event = "search settings".into();
            return vec![Effect::Redraw];
        }
        Vec::new()
    }

    pub fn paste_text(&mut self, text: &str) -> Vec<Effect> {
        if let Some(ModalState::Editor(editor)) = self.modal.as_mut()
            && self.focus == Some(Hit::ModalField(editor.focus))
            && let Some(field) = editor.focused_mut()
        {
            field.insert_text(text);
            editor.error = None;
            return vec![Effect::Redraw];
        }
        if self.settings_search_focus && self.modal.is_none() {
            self.settings_query.push_str(text);
            return vec![Effect::Redraw];
        }
        Vec::new()
    }

    pub fn key_input(&mut self, key: u32) -> Vec<Effect> {
        self.key_input_mod(key, false)
    }

    pub fn key_input_mod(&mut self, key: u32, shift: bool) -> Vec<Effect> {
        if self.context_menu.is_some() {
            return match key {
                0x1B => self.close_context_menu(),
                0x09 => self.move_focus(shift),
                0x26 | 0x28 => self.move_focus(key == 0x26),
                0x0D | 0x20 => match self.focus {
                    Some(hit @ Hit::ContextMenuItem(_)) => self.activate_hit(hit),
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            };
        }
        self.hide_tooltip();
        if self.settings_search_focus && self.modal.is_none() {
            return match key {
                0x1B => {
                    self.settings_query.clear();
                    self.settings_search_focus = false;
                    self.last_event = "search cleared".into();
                    vec![Effect::Redraw]
                }
                0x08 => {
                    self.settings_query.pop();
                    vec![Effect::Redraw]
                }
                0x0D => {
                    self.settings_search_focus = false;
                    vec![Effect::Redraw]
                }
                0x09 => {
                    self.settings_search_focus = false;
                    self.move_focus(shift)
                }
                0x26 | 0x28 => {
                    self.settings_search_focus = false;
                    self.move_focus(key == 0x26)
                }
                _ => Vec::new(),
            };
        }
        match self.modal.clone() {
            Some(ModalState::ProfileImport(_)) => match key {
                0x09 => self.move_focus(shift),
                0x26 | 0x28 => self.profile_scroll(if key == 0x26 { -1 } else { 1 }),
                0x21 => self.profile_scroll(-6),
                0x22 => self.profile_scroll(6),
                0x25 | 0x27 => self.move_focus(key == 0x27),
                0x0D | 0x20 => match self.focus {
                    Some(hit)
                        if matches!(
                            hit,
                            Hit::ProfileApply
                                | Hit::ProfileExportCurrent
                                | Hit::ProfileRestartApply
                                | Hit::ProfileRestartSkip
                                | Hit::ProfileCancel
                        ) =>
                    {
                        self.activate_hit(hit)
                    }
                    _ => Vec::new(),
                },
                0x1B => {
                    if self.hit_disabled_reason(Hit::ProfileCancel).is_none() {
                        self.activate_hit(Hit::ProfileCancel)
                    } else {
                        Vec::new()
                    }
                }
                _ => Vec::new(),
            },
            Some(ModalState::Editor(mut editor)) => match key {
                0x1B => self.cancel_modal(),
                0x0D => {
                    if self.focus == Some(Hit::ModalCancel) {
                        self.cancel_modal()
                    } else {
                        self.modal = Some(ModalState::Editor(editor));
                        self.editor_commit()
                    }
                }
                0x20 if matches!(self.focus, Some(Hit::ModalConfirm | Hit::ModalCancel)) => {
                    if self.focus == Some(Hit::ModalCancel) {
                        self.cancel_modal()
                    } else {
                        self.modal = Some(ModalState::Editor(editor));
                        self.editor_commit()
                    }
                }
                0x09 => self.move_focus(shift),
                0x08 => {
                    if let Some(field) = editor.focused_mut() {
                        field.backspace();
                    }
                    editor.error = None;
                    self.modal = Some(ModalState::Editor(editor));
                    vec![Effect::Redraw]
                }
                0x2E => {
                    if let Some(field) = editor.focused_mut() {
                        field.delete();
                    }
                    editor.error = None;
                    self.modal = Some(ModalState::Editor(editor));
                    vec![Effect::Redraw]
                }
                0x25 => {
                    if let Some(field) = editor.focused_mut() {
                        field.move_left();
                    }
                    self.modal = Some(ModalState::Editor(editor));
                    vec![Effect::Redraw]
                }
                0x27 => {
                    if let Some(field) = editor.focused_mut() {
                        field.move_right();
                    }
                    self.modal = Some(ModalState::Editor(editor));
                    vec![Effect::Redraw]
                }
                0x24 => {
                    if let Some(field) = editor.focused_mut() {
                        field.home();
                    }
                    self.modal = Some(ModalState::Editor(editor));
                    vec![Effect::Redraw]
                }
                0x23 => {
                    if let Some(field) = editor.focused_mut() {
                        field.end();
                    }
                    self.modal = Some(ModalState::Editor(editor));
                    vec![Effect::Redraw]
                }
                _ => {
                    self.modal = Some(ModalState::Editor(editor));
                    vec![Effect::Redraw]
                }
            },
            Some(ModalState::Confirm { .. }) => match key {
                0x0D | 0x20 => {
                    let focus = self.focus;
                    if focus == Some(Hit::ModalCancel) {
                        self.cancel_modal()
                    } else {
                        self.confirm_modal()
                    }
                }
                0x1B => self.cancel_modal(),
                0x09 => self.move_focus(shift),
                0x25 | 0x27 => self.move_focus(key == 0x27),
                _ => vec![Effect::Redraw],
            },
            None => match key {
                0x09 => self.move_focus(shift),
                0x1B => {
                    if self.overlay.has_active_draft()
                        && self.overlay_reset_disable_reason().is_none()
                    {
                        self.overlay_reset()
                    } else if self.focus.is_some() {
                        self.focus = None;
                        vec![Effect::Redraw]
                    } else {
                        Vec::new()
                    }
                }
                0x0D | 0x20 => match self.focus {
                    Some(hit) => self.activate_hit(hit),
                    None => Vec::new(),
                },
                0x21 => self.scroll_by(-360.0),
                0x22 => self.scroll_by(360.0),
                0x24 if matches!(self.focus, Some(Hit::OverlayGrip(_))) => {
                    self.overlay_nudge(-if shift { 5.0 } else { 1.0 }, 0.0)
                }
                0x27 if matches!(self.focus, Some(Hit::OverlayGrip(_))) => {
                    self.overlay_nudge(if shift { 5.0 } else { 1.0 }, 0.0)
                }
                0x26 if matches!(self.focus, Some(Hit::OverlayGrip(_))) => {
                    self.overlay_nudge(0.0, if shift { 5.0 } else { 1.0 })
                }
                0x28 if matches!(self.focus, Some(Hit::OverlayGrip(_))) => {
                    self.overlay_nudge(0.0, -if shift { 5.0 } else { 1.0 })
                }
                0x24 if self.focus == Some(Hit::GimbalPad) => self.nudge_gimbal(-1.0, 0.0),
                0x27 if self.focus == Some(Hit::GimbalPad) => self.nudge_gimbal(1.0, 0.0),
                0x26 if self.focus == Some(Hit::GimbalPad) => self.nudge_gimbal(0.0, 1.0),
                0x28 if self.focus == Some(Hit::GimbalPad) => self.nudge_gimbal(0.0, -1.0),
                0x25 if self.focus == Some(Hit::BrightnessSlider) => self.nudge_brightness(-1.0),
                0x27 if self.focus == Some(Hit::BrightnessSlider) => self.nudge_brightness(1.0),
                0x26 => self.scroll_by(-60.0),
                0x28 => self.scroll_by(60.0),
                0x4C => {
                    self.dark = !self.dark;
                    vec![Effect::ThemeChanged(self.dark), Effect::Redraw]
                }
                _ => Vec::new(),
            },
        }
    }

    pub fn last_draft_summary(&self) -> Option<String> {
        let field = self
            .field_drafts
            .iter()
            .next()
            .map(|(path, value)| format!("{path} → {}", format_json_value(value)));
        let action = self.action_drafts.iter().next().map(|(action, params)| {
            let pairs: Vec<String> = params
                .iter()
                .map(|(name, value)| format!("{name}={}", format_json_value(value)))
                .collect();
            format!("{action} ({})", pairs.join(", "))
        });
        field.or(action).or_else(|| {
            self.modal.as_ref().map(|modal| match modal {
                ModalState::Confirm { title, .. } => format!("confirm {title}"),
                ModalState::Editor(editor) => format!("editing {}", editor.title),
                ModalState::ProfileImport(import) => {
                    format!("profile import {}", import.file_name)
                }
            })
        })
    }
}

fn stepped_value(
    current: f64,
    direction: i8,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    precision: Option<f64>,
) -> f64 {
    let step = step
        .filter(|step| *step > 0.0)
        .or_else(|| match (min, max) {
            (Some(min), Some(max)) if max > min => {
                Some(round_power((max - min) / 100.0, precision))
            }
            _ => Some(1.0),
        })
        .unwrap_or(1.0);
    let raw = current + f64::from(direction) * step;
    let lower = min.unwrap_or(f64::NEG_INFINITY);
    let upper = max.unwrap_or(f64::INFINITY);
    let clamped = raw.clamp(lower, upper);
    let factor = precision
        .map(|precision| 1.0 / precision)
        .unwrap_or(1.0)
        .max(1.0);
    (clamped * factor).round() / factor
}

fn round_power(value: f64, precision: Option<f64>) -> f64 {
    let precision = precision.filter(|value| *value > 0.0).unwrap_or(0.01);
    let factor = (1.0 / precision).max(1.0);
    (value * factor).round() / factor
}
