use super::*;

impl State {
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
}
