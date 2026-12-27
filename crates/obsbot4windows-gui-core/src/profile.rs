use crate::binding::{FieldKind, FieldView, format_json_value};
use crate::editor::ModalState;
use crate::model::{Effect, Hit, State, UiCommand};
use obsbot_proto::values::same;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const PROFILE_SCHEMA_VERSION: u32 = 1;
pub const PROFILE_MODEL: &str = "tiny2lite";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub schema_version: u32,
    pub model: String,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware: Option<String>,
    #[serde(default)]
    pub settings: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProfileChange {
    pub path: String,
    pub label: String,
    pub old: Option<Value>,
    pub old_text: String,
    pub new: Value,
    pub new_text: String,
    pub warnings: Vec<String>,
}

impl ProfileChange {
    pub fn restart(&self) -> bool {
        self.warnings.iter().any(|warning| warning == "restart")
    }

    pub fn destructive(&self) -> bool {
        self.warnings.iter().any(|warning| warning == "destructive")
    }

    pub fn risky(&self) -> bool {
        self.restart() || self.destructive()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportPlan {
    pub model: String,
    pub created_at: String,
    pub warnings: Vec<String>,
    pub changes: Vec<ProfileChange>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChangeStatus {
    Pending,
    Applied,
    Skipped(String),
    Failed(String),
}

impl ChangeStatus {
    pub fn text(&self) -> String {
        match self {
            ChangeStatus::Pending => "pending".into(),
            ChangeStatus::Applied => "applied".into(),
            ChangeStatus::Skipped(reason) => format!("skipped ({reason})"),
            ChangeStatus::Failed(reason) => format!("failed ({reason})"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportPhase {
    Preview,
    ConfirmRestart,
    Applying,
    Finished,
    Failed,
    Rejected,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProfileImportState {
    pub file_name: String,
    pub plan: ImportPlan,
    pub results: Vec<ChangeStatus>,
    pub index: usize,
    pub phase: ImportPhase,
    pub confirmed_index: Option<usize>,
    pub awaiting_set: Option<String>,
    pub awaiting_refresh: bool,
    pub errors: Vec<String>,
    pub error: Option<String>,
    pub message: Option<String>,
    pub scroll_lines: usize,
}

impl ProfileImportState {
    pub fn new(file_name: String, plan: ImportPlan) -> Self {
        let results = vec![ChangeStatus::Pending; plan.changes.len()];
        Self {
            file_name,
            plan,
            results,
            index: 0,
            phase: ImportPhase::Preview,
            confirmed_index: None,
            awaiting_set: None,
            awaiting_refresh: false,
            errors: Vec::new(),
            error: None,
            message: None,
            scroll_lines: 0,
        }
    }

    pub fn rejected(file_name: String, errors: Vec<String>) -> Self {
        Self {
            file_name,
            plan: ImportPlan {
                model: String::new(),
                created_at: String::new(),
                warnings: Vec::new(),
                changes: Vec::new(),
            },
            results: Vec::new(),
            index: 0,
            phase: ImportPhase::Rejected,
            confirmed_index: None,
            awaiting_set: None,
            awaiting_refresh: false,
            errors,
            error: None,
            message: None,
            scroll_lines: 0,
        }
    }

    pub fn applied_count(&self) -> usize {
        self.results
            .iter()
            .filter(|status| matches!(status, ChangeStatus::Applied))
            .count()
    }

    pub fn skipped_count(&self) -> usize {
        self.results
            .iter()
            .filter(|status| matches!(status, ChangeStatus::Skipped(_)))
            .count()
    }

    pub fn failed_count(&self) -> usize {
        self.results
            .iter()
            .filter(|status| matches!(status, ChangeStatus::Failed(_)))
            .count()
    }

    pub fn confirm_change(&self) -> Option<&ProfileChange> {
        let index = self.index;
        self.plan.changes.get(index)
    }
}

pub fn excluded_path(path: &str) -> bool {
    matches!(
        path,
        "asleep"
            | "on_air.active"
            | "on_air.apps"
            | "gimbal.pan"
            | "gimbal.tilt"
            | "image.frame_rate"
            | "tracking.target.detected"
            | "tracking.target.box"
            | "presets"
            | "views"
            | "sleep.wake_zoom"
    ) || path.starts_with("on_air.")
        || path.starts_with("tracking.target.")
}

pub fn exportable<'a>(state: &'a State, path: &str) -> Option<&'a FieldView> {
    if excluded_path(path) {
        return None;
    }
    let field = state.field(path)?;
    if field.readonly || !(field.writable || field.writable_null) {
        return None;
    }
    if matches!(field.kind, FieldKind::List | FieldKind::Other) {
        return None;
    }
    Some(field)
}

pub fn utc_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    format_timestamp(seconds)
}

pub fn format_timestamp(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn export_profile(state: &State, created_at: &str) -> Result<Profile, String> {
    if state.device_id.is_none() {
        return Err("no camera selected".into());
    }
    let model = state
        .device_model()
        .ok_or_else(|| "camera model unavailable".to_string())?
        .to_string();
    if model != PROFILE_MODEL {
        return Err(format!("profiles are not supported for model {model}"));
    }
    let raw = state
        .raw_state
        .as_ref()
        .ok_or_else(|| "camera state unavailable".to_string())?;
    let mut settings = BTreeMap::new();
    for path in state.fields.keys() {
        let Some(field) = exportable(state, path) else {
            continue;
        };
        let Some(value) = raw.at(path).cloned() else {
            continue;
        };
        if value.is_null() && !(field.nullable || field.writable_null) {
            continue;
        }
        let normalized =
            validate_leaf_value(field, &value, true).map_err(|error| format!("{path}: {error}"))?;
        settings.insert(path.clone(), normalized);
    }
    Ok(Profile {
        schema_version: PROFILE_SCHEMA_VERSION,
        model,
        created_at: created_at.to_string(),
        firmware: state.firmware().map(str::to_string),
        settings,
    })
}

pub fn profile_json(state: &State) -> Result<String, String> {
    let profile = export_profile(state, &utc_timestamp())?;
    serde_json::to_string_pretty(&profile).map_err(|error| error.to_string())
}

pub fn parse_profile(text: &str) -> Result<Profile, String> {
    serde_json::from_str::<Profile>(text).map_err(|error| error.to_string())
}

pub fn validate_profile(state: &State, profile: &Profile) -> Result<ImportPlan, Vec<String>> {
    let mut errors = Vec::new();
    if profile.schema_version != PROFILE_SCHEMA_VERSION {
        errors.push(format!(
            "unsupported schema_version {} (expected {PROFILE_SCHEMA_VERSION})",
            profile.schema_version
        ));
    }
    let Some(model) = state.device_model() else {
        errors.push("no camera selected".into());
        return Err(errors);
    };
    if model != PROFILE_MODEL {
        errors.push(format!(
            "profiles are not supported for camera model {model}"
        ));
    }
    if profile.model != model {
        errors.push(format!(
            "profile model {} does not match camera model {model}",
            profile.model
        ));
    }
    let Some(raw) = state.raw_state.as_ref() else {
        errors.push("camera state unavailable".into());
        return Err(errors);
    };
    let mut warnings = Vec::new();
    if let Some(firmware) = &profile.firmware
        && state.firmware().is_some_and(|current| current != firmware)
    {
        warnings.push(format!(
            "profile firmware {firmware} differs from camera firmware {}",
            state.firmware().unwrap_or("unknown")
        ));
    }
    let mut changes = Vec::new();
    for (path, value) in &profile.settings {
        if excluded_path(path) {
            errors.push(format!("{path}: setting is volatile or not exportable"));
            continue;
        }
        let Some(field) = state.field(path) else {
            errors.push(format!("{path}: unknown setting"));
            continue;
        };
        if field.readonly || !(field.writable || field.writable_null) {
            errors.push(format!("{path}: setting is not writable"));
            continue;
        }
        let normalized = match validate_leaf_value(field, value, false) {
            Ok(normalized) => normalized,
            Err(error) => {
                errors.push(format!("{path}: {error}"));
                continue;
            }
        };
        let old = raw.at(path).cloned();
        if old.as_ref().is_some_and(|old| same(old, &normalized)) {
            continue;
        }
        let old_text = old
            .as_ref()
            .map(|value| value_display(field, value))
            .unwrap_or_else(|| "not set".into());
        let new_text = value_display(field, &normalized);
        changes.push(ProfileChange {
            path: path.clone(),
            label: field.label.clone(),
            old,
            old_text,
            new: normalized,
            new_text,
            warnings: field.warnings.clone(),
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    changes.sort_by(|a, b| {
        (a.risky(), a.destructive(), a.path.as_str()).cmp(&(
            b.risky(),
            b.destructive(),
            b.path.as_str(),
        ))
    });
    Ok(ImportPlan {
        model: profile.model.clone(),
        created_at: profile.created_at.clone(),
        warnings,
        changes,
    })
}

fn validate_leaf_value(field: &FieldView, value: &Value, exporting: bool) -> Result<Value, String> {
    if value.is_null() {
        if field.nullable || field.writable_null {
            return Ok(Value::Null);
        }
        return Err(format!("{} cannot be cleared", field.label));
    }
    match field.kind {
        FieldKind::Bool => {
            let boolean = value
                .as_bool()
                .ok_or_else(|| format!("{} must be on or off", field.label))?;
            let allowed = field.allowed_values();
            let token = if boolean { "true" } else { "false" };
            if !allowed.is_empty() && !allowed.iter().any(|item| item == token) {
                return Err(format!("{} cannot be set to {token}", field.label));
            }
            Ok(Value::Bool(boolean))
        }
        FieldKind::Number => crate::editor::parse_setting_draft(field, value).map_err(|error| {
            if exporting {
                error
            } else {
                format!("invalid number: {error}")
            }
        }),
        FieldKind::String => crate::editor::parse_setting_draft(field, value),
        FieldKind::Enum => {
            let text = value
                .as_str()
                .ok_or_else(|| format!("{} must be one of the listed values", field.label))?;
            let allowed = field.allowed_values();
            if !allowed.is_empty() && !allowed.iter().any(|item| item == text) {
                return Err(format!(
                    "{} must be one of {}",
                    field.label,
                    allowed.join(", ")
                ));
            }
            Ok(Value::String(text.to_string()))
        }
        FieldKind::Range | FieldKind::Pose | FieldKind::Point | FieldKind::Box => {
            let object = value
                .as_object()
                .ok_or_else(|| format!("{} must be an object", field.label))?;
            if field.components.is_empty() {
                return Err(format!("{} has no described components", field.label));
            }
            let mut result = Map::new();
            for key in object.keys() {
                if !field
                    .components
                    .iter()
                    .any(|component| &component.key == key)
                {
                    return Err(format!("unknown component {key} for {}", field.label));
                }
            }
            for component in &field.components {
                let component_value = object
                    .get(&component.key)
                    .ok_or_else(|| {
                        format!("{} is missing component {}", field.label, component.key)
                    })?
                    .as_f64()
                    .ok_or_else(|| {
                        format!("{} {} must be a number", field.label, component.label)
                    })?;
                if !component_value.is_finite() {
                    return Err(format!(
                        "{} {} must be finite",
                        field.label, component.label
                    ));
                }
                if let Some(min) = component.min
                    && component_value < min - 1e-9
                {
                    return Err(format!(
                        "{} {} must be at least {min}",
                        field.label, component.label
                    ));
                }
                if let Some(max) = component.max
                    && component_value > max + 1e-9
                {
                    return Err(format!(
                        "{} {} must be at most {max}",
                        field.label, component.label
                    ));
                }
                let rounded = component
                    .precision
                    .map(|precision| obsbot_proto::values::rounded(component_value, precision))
                    .unwrap_or_else(|| Value::from(component_value));
                result.insert(component.key.clone(), rounded);
            }
            Ok(Value::Object(result))
        }
        FieldKind::List | FieldKind::Other => {
            Err(format!("{} is not supported in profiles", field.label))
        }
    }
}

impl State {
    pub fn begin_profile_import(&mut self, text: &str, file_name: &str) -> Vec<Effect> {
        let parsed = match parse_profile(text) {
            Ok(profile) => profile,
            Err(error) => {
                let import = ProfileImportState::rejected(file_name.to_string(), vec![error]);
                self.open_import_modal(import);
                return vec![Effect::Redraw];
            }
        };
        match validate_profile(self, &parsed) {
            Ok(plan) => {
                let import = ProfileImportState::new(file_name.to_string(), plan);
                self.open_import_modal(import);
                vec![Effect::Redraw]
            }
            Err(errors) => {
                let import = ProfileImportState::rejected(file_name.to_string(), errors);
                self.open_import_modal(import);
                vec![Effect::Redraw]
            }
        }
    }

    fn open_import_modal(&mut self, import: ProfileImportState) {
        let rejected = import.phase == ImportPhase::Rejected;
        self.focus_restore = self.focus;
        self.focus = Some(if rejected {
            Hit::ProfileCancel
        } else {
            Hit::ProfileApply
        });
        self.focus_visible = true;
        self.modal = Some(ModalState::ProfileImport(import));
        self.last_event = "profile import preview".into();
    }

    pub fn profile_export_json(&self) -> Result<String, String> {
        profile_json(self)
    }

    pub fn take_pending_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.pending_effects)
    }

    pub fn profile_advance_import(&mut self) -> Vec<Effect> {
        let Some(ModalState::ProfileImport(mut import)) = self.modal.clone() else {
            return vec![Effect::Redraw];
        };
        if import.phase != ImportPhase::Applying {
            return vec![Effect::Redraw];
        }
        loop {
            if import.index >= import.plan.changes.len() {
                import.phase = ImportPhase::Finished;
                import.awaiting_set = None;
                import.awaiting_refresh = false;
                self.last_event = format!(
                    "profile import finished: {} applied, {} skipped, {} failed",
                    import.applied_count(),
                    import.skipped_count(),
                    import.failed_count()
                );
                self.record_event(self.last_event.clone());
                self.modal = Some(ModalState::ProfileImport(import));
                return vec![Effect::Redraw];
            }
            let change = import.plan.changes[import.index].clone();
            if !matches!(import.results[import.index], ChangeStatus::Pending) {
                import.index += 1;
                continue;
            }
            if let Some(reason) = self.field_disable_reason(&change.path) {
                import.results[import.index] =
                    ChangeStatus::Skipped(format!("unavailable: {reason}"));
                import.index += 1;
                continue;
            }
            if change.risky() && import.confirmed_index != Some(import.index) {
                import.phase = ImportPhase::ConfirmRestart;
                import.awaiting_set = None;
                self.focus = Some(Hit::ProfileRestartApply);
                self.focus_visible = true;
                self.modal = Some(ModalState::ProfileImport(import));
                self.last_event = format!("confirm {} before applying", change.path);
                return vec![Effect::Redraw];
            }
            import.awaiting_set = Some(change.path.clone());
            import.awaiting_refresh = false;
            import.phase = ImportPhase::Applying;
            self.modal = Some(ModalState::ProfileImport(import));
            self.last_event = format!("profile apply {}", change.path);
            self.record_event(self.last_event.clone());
            return vec![
                Effect::Command(UiCommand::Set {
                    path: change.path,
                    value: change.new,
                }),
                Effect::Redraw,
            ];
        }
    }

    pub fn profile_command_finished(
        &mut self,
        command: &UiCommand,
        result: &Result<(), String>,
    ) -> bool {
        let Some(ModalState::ProfileImport(mut import)) = self.modal.clone() else {
            return false;
        };
        if import.phase != ImportPhase::Applying {
            return false;
        }
        if let UiCommand::Set { path, .. } = command
            && import.awaiting_set.as_deref() == Some(path.as_str())
        {
            import.awaiting_set = None;
            match result {
                Ok(()) => {
                    if import.index < import.results.len() {
                        import.results[import.index] = ChangeStatus::Applied;
                    }
                    import.awaiting_refresh = true;
                    import.phase = ImportPhase::Applying;
                    self.modal = Some(ModalState::ProfileImport(import));
                    self.pending_effects
                        .push(Effect::Command(UiCommand::GetState));
                    self.pending_effects.push(Effect::Redraw);
                }
                Err(message) => {
                    if import.index < import.results.len() {
                        import.results[import.index] = ChangeStatus::Failed(message.clone());
                    }
                    import.phase = ImportPhase::Failed;
                    import.error = Some(message.clone());
                    import.message = Some(format!("import stopped on {path}: {message}"));
                    self.modal = Some(ModalState::ProfileImport(import));
                    self.pending_effects.push(Effect::Redraw);
                }
            }
            return true;
        }
        if matches!(command, UiCommand::GetState) && import.awaiting_refresh {
            import.awaiting_refresh = false;
            match result {
                Ok(()) => {
                    import.index += 1;
                    import.awaiting_set = None;
                    import.phase = ImportPhase::Applying;
                    self.modal = Some(ModalState::ProfileImport(import));
                    let effects = self.profile_advance_import();
                    self.pending_effects.extend(effects);
                }
                Err(message) => {
                    import.phase = ImportPhase::Failed;
                    import.error = Some(message.clone());
                    import.message = Some(format!("state refresh failed: {message}"));
                    self.modal = Some(ModalState::ProfileImport(import));
                    self.pending_effects.push(Effect::Redraw);
                }
            }
            return true;
        }
        false
    }

    pub fn profile_modal(&self) -> Option<&ProfileImportState> {
        match &self.modal {
            Some(ModalState::ProfileImport(import)) => Some(import),
            _ => None,
        }
    }

    pub fn profile_modal_mut(&mut self) -> Option<&mut ProfileImportState> {
        match &mut self.modal {
            Some(ModalState::ProfileImport(import)) => Some(import),
            _ => None,
        }
    }

    pub fn profile_scroll(&mut self, delta: i32) -> Vec<Effect> {
        if let Some(import) = self.profile_modal_mut() {
            let next = (import.scroll_lines as i32 + delta).max(0) as usize;
            if next != import.scroll_lines {
                import.scroll_lines = next;
                return vec![Effect::Redraw];
            }
        }
        Vec::new()
    }

    pub fn profile_change_export_current(&mut self) -> Vec<Effect> {
        vec![Effect::ExportProfile, Effect::Redraw]
    }
}

pub fn value_display(field: &FieldView, value: &Value) -> String {
    if value.is_null() {
        return "not set".into();
    }
    let text = format_json_value(value);
    match &field.unit {
        Some(unit) if value.is_number() => format!("{text} {unit}"),
        _ => text,
    }
}
