use crate::model::{ConnectionState, State};
use obsbot_proto::description::{
    Action, Asleep, Bound, Description, Requirement, Setting, SettingType, Unit, UnitSpec, Warning,
};
use obsbot_proto::values::{number, rounded};
use obsbot_proto::{Device, HelloOk, State as ProtoState};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Bool,
    Enum,
    Number,
    Range,
    Pose,
    Point,
    Box,
    String,
    List,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsleepKind {
    Accepted,
    Ignored,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    Missing,
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    Complex(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RequirementView {
    pub path: String,
    pub equals: Value,
    pub text: String,
    pub met: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComponentView {
    pub key: String,
    pub label: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub precision: Option<f64>,
    pub unit: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldView {
    pub path: String,
    pub label: String,
    pub kind: FieldKind,
    pub readonly: bool,
    pub writable: bool,
    pub nullable: bool,
    pub writable_null: bool,
    pub readback: bool,
    pub value: FieldValue,
    pub unit: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub precision: Option<f64>,
    pub max_len: Option<u32>,
    pub ascii: bool,
    pub values: Vec<String>,
    pub writable_values: Vec<String>,
    pub components: Vec<ComponentView>,
    pub pending: Option<Value>,
    pub unread: bool,
    pub asleep_behavior: AsleepKind,
    pub requires: Vec<RequirementView>,
    pub settle_ms: Option<u32>,
    pub live: Option<String>,
    pub no_readback: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamView {
    pub name: String,
    pub label: String,
    pub kind: FieldKind,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub precision: Option<f64>,
    pub unit: Option<String>,
    pub values: Vec<String>,
    pub writable_values: Vec<String>,
    pub components: Vec<ComponentView>,
    pub max_len: Option<u32>,
    pub ascii: bool,
    pub nullable: bool,
    pub writable_null: bool,
    pub optional: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionView {
    pub name: String,
    pub label: String,
    pub params: BTreeMap<String, ParamView>,
    pub asleep: AsleepKind,
    pub requires: Vec<RequirementView>,
    pub warning: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GimbalRange {
    pub pan_min: f32,
    pub pan_max: f32,
    pub tilt_min: f32,
    pub tilt_max: f32,
    pub turn_pan: Option<(f32, f32)>,
    pub turn_tilt: Option<(f32, f32)>,
}

impl FieldView {
    pub fn number(&self) -> Option<f64> {
        match self.value {
            FieldValue::Number(x) => Some(x),
            _ => None,
        }
    }

    pub fn boolean(&self) -> Option<bool> {
        match self.value {
            FieldValue::Bool(b) => Some(b),
            _ => None,
        }
    }

    pub fn text_value(&self) -> Option<&str> {
        match &self.value {
            FieldValue::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn value_text(&self) -> String {
        let raw = match &self.value {
            FieldValue::Missing => "—".to_string(),
            FieldValue::Null => "Not set".to_string(),
            FieldValue::Bool(b) => {
                if *b {
                    "On".to_string()
                } else {
                    "Off".to_string()
                }
            }
            FieldValue::Number(x) => {
                let value = self
                    .precision
                    .map(|p| rounded(*x, p))
                    .unwrap_or_else(|| number(*x));
                value.to_string()
            }
            FieldValue::Text(text) => text.clone(),
            FieldValue::Complex(text) => text.clone(),
        };
        match &self.unit {
            Some(unit) if matches!(self.value, FieldValue::Number(_)) => format!("{raw} {unit}"),
            _ => raw,
        }
    }

    pub fn pending_text(&self) -> Option<String> {
        self.pending.as_ref().map(format_json_value)
    }

    pub fn constraints_text(&self) -> String {
        match self.kind {
            FieldKind::Enum => {
                let list = if self.writable_values.is_empty() {
                    &self.values
                } else {
                    &self.writable_values
                };
                if list.is_empty() {
                    "no values".to_string()
                } else {
                    format!("one of {}", list.join(" | "))
                }
            }
            FieldKind::Bool => {
                if self.writable_values.len() == 1 && self.writable_values[0] == "true" {
                    "on only".to_string()
                } else if self.writable_values.len() == 1 && self.writable_values[0] == "false" {
                    "off only".to_string()
                } else {
                    "on or off".to_string()
                }
            }
            FieldKind::Number => {
                let mut parts = Vec::new();
                match (self.min, self.max) {
                    (Some(min), Some(max)) => parts.push(format!(
                        "{min}–{max}{}",
                        self.unit
                            .as_ref()
                            .map(|u| format!(" {u}"))
                            .unwrap_or_default()
                    )),
                    (Some(min), None) => parts.push(format!("≥ {min}")),
                    (None, Some(max)) => parts.push(format!("≤ {max}")),
                    _ => {}
                }
                if let Some(step) = self.step {
                    parts.push(format!("step {step}"));
                }
                if parts.is_empty() {
                    "number".to_string()
                } else {
                    parts.join(" · ")
                }
            }
            _ => {
                if self.no_readback {
                    "cannot be read back".to_string()
                } else if self.nullable {
                    "nullable".to_string()
                } else {
                    String::new()
                }
            }
        }
    }

    pub fn field_detail(&self) -> String {
        let mut parts = vec![self.path.clone()];
        let constraints = self.constraints_text();
        if !constraints.is_empty() {
            parts.push(constraints);
        }
        if self.no_readback {
            parts.push("no readback".to_string());
        }
        if let Some(settle) = self.settle_ms {
            parts.push(format!("settle {settle} ms"));
        }
        if self.asleep_behavior == AsleepKind::Ignored {
            parts.push("ignored while asleep".to_string());
        }
        if let Some(live) = &self.live {
            parts.push(format!("live {live}"));
        }
        for warning in &self.warnings {
            parts.push(warning_label(warning).to_lowercase());
        }
        if let Some(pending) = self.pending_text() {
            parts.push(format!("pending {pending}"));
        }
        if self.unread {
            parts.push("unread".to_string());
        }
        parts.join(" · ")
    }

    pub fn row_state_text(&self) -> String {
        let mut parts = Vec::new();
        for warning in &self.warnings {
            parts.push(warning_label(warning).to_string());
        }
        if let Some(pending) = self.pending_text() {
            parts.push(format!("Pending {pending}"));
        }
        if self.unread {
            parts.push("Unread".to_string());
        }
        parts.join(" · ")
    }

    pub fn allowed_values(&self) -> Vec<String> {
        if self.kind == FieldKind::Bool {
            if self.writable_values.is_empty() {
                vec!["true".to_string(), "false".to_string()]
            } else {
                self.writable_values.clone()
            }
        } else if self.writable_values.is_empty() {
            self.values.clone()
        } else {
            self.writable_values.clone()
        }
    }

    pub fn has_value_editor(&self) -> bool {
        !self.readonly
            && !matches!(
                self.kind,
                FieldKind::Bool | FieldKind::Enum | FieldKind::List
            )
    }
}

pub fn warning_label(warning: &str) -> &'static str {
    match warning {
        "restart" => "Restarts camera",
        "destructive" => "Destructive",
        _ => "Warning",
    }
}

pub fn format_json_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Null => "not set".to_string(),
        other => other.to_string(),
    }
}

fn map_kind(kind: &SettingType) -> FieldKind {
    match kind {
        SettingType::Bool => FieldKind::Bool,
        SettingType::Enum => FieldKind::Enum,
        SettingType::Number => FieldKind::Number,
        SettingType::Range => FieldKind::Range,
        SettingType::Pose => FieldKind::Pose,
        SettingType::Point => FieldKind::Point,
        SettingType::Box => FieldKind::Box,
        SettingType::String => FieldKind::String,
        SettingType::List => FieldKind::List,
        SettingType::Other(_) => FieldKind::Other,
        _ => FieldKind::Other,
    }
}

fn map_asleep(asleep: &Asleep) -> AsleepKind {
    match asleep {
        Asleep::Accepted => AsleepKind::Accepted,
        Asleep::Ignored => AsleepKind::Ignored,
        _ => AsleepKind::Unknown,
    }
}

fn unit_label(unit: &Unit) -> String {
    match unit {
        Unit::Deg => "deg".to_string(),
        Unit::DegPerSecond => "deg/s".to_string(),
        Unit::Microseconds => "µs".to_string(),
        Unit::Seconds => "s".to_string(),
        Unit::Kelvin => "K".to_string(),
        Unit::Percent => "%".to_string(),
        Unit::Factor => "×".to_string(),
        Unit::Fraction => "fraction".to_string(),
        Unit::Fps => "fps".to_string(),
        Unit::Other(text) => text.clone(),
        _ => "unit".to_string(),
    }
}

fn unit_text(unit: &UnitSpec) -> String {
    match unit {
        UnitSpec::Each(_) => "mixed".to_string(),
        UnitSpec::One(unit) => unit_label(unit),
    }
}

fn warning_text(warning: &Warning) -> String {
    match warning {
        Warning::Restart => "restart".to_string(),
        Warning::Destructive => "destructive".to_string(),
        Warning::Other(text) => text.clone(),
        _ => "warning".to_string(),
    }
}

fn single_bound(bound: &Option<Bound>) -> Option<f64> {
    bound.as_ref().and_then(|b| b.get(None))
}

fn component_bound(bound: &Option<Bound>, key: &str) -> Option<f64> {
    bound.as_ref().and_then(|b| b.get(Some(key)))
}

fn component_unit(unit: &Option<UnitSpec>, key: &str) -> Option<String> {
    match unit {
        Some(UnitSpec::One(value)) => Some(unit_label(value)),
        Some(UnitSpec::Each(map)) => map.get(key).map(unit_label),
        _ => None,
    }
}

fn component_label(key: &str) -> String {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn component_views(setting: &Setting) -> Vec<ComponentView> {
    let Some(keys) = setting.kind.components() else {
        return Vec::new();
    };
    keys.iter()
        .map(|key| ComponentView {
            key: (*key).to_string(),
            label: component_label(key),
            min: component_bound(&setting.min, key),
            max: component_bound(&setting.max, key),
            step: component_bound(&setting.step, key),
            precision: component_bound(&setting.precision, key),
            unit: component_unit(&setting.unit, key),
        })
        .collect()
}

fn requirement_text(desc: &Description, path: &str, equals: &Value) -> String {
    let label = desc
        .settings
        .get(path)
        .map(|setting| setting.label.as_str())
        .unwrap_or(path);
    let value = if let Some(setting) = desc.settings.get(path)
        && matches!(setting.kind, SettingType::Bool)
        && let Some(flag) = equals.as_bool()
    {
        if flag { "On" } else { "Off" }.to_string()
    } else {
        format_json_value(equals)
    };
    format!("Requires {label} = {value}")
}

fn requirement_views(
    desc: &Description,
    requirements: &[Requirement],
    state: &ProtoState,
) -> Vec<RequirementView> {
    requirements
        .iter()
        .map(|req| RequirementView {
            path: req.path.clone(),
            equals: req.equals.clone(),
            met: state
                .at(&req.path)
                .is_some_and(|value| obsbot_proto::values::same(value, &req.equals)),
            text: requirement_text(desc, &req.path, &req.equals),
        })
        .collect()
}

fn map_value(value: Option<&Value>) -> FieldValue {
    match value {
        None => FieldValue::Missing,
        Some(Value::Null) => FieldValue::Null,
        Some(Value::Bool(b)) => FieldValue::Bool(*b),
        Some(Value::Number(n)) => FieldValue::Number(n.as_f64().unwrap_or(0.0)),
        Some(Value::String(text)) => FieldValue::Text(text.clone()),
        Some(other) => FieldValue::Complex(other.to_string()),
    }
}

pub fn field_views(desc: &Description, state: &ProtoState) -> BTreeMap<String, FieldView> {
    desc.settings
        .iter()
        .map(|(path, setting)| (path.clone(), field_view(desc, path, setting, state)))
        .collect()
}

fn field_view(desc: &Description, path: &str, setting: &Setting, state: &ProtoState) -> FieldView {
    FieldView {
        path: path.to_string(),
        label: setting.label.clone(),
        kind: map_kind(&setting.kind),
        readonly: setting.readonly,
        writable: !setting.readonly || setting.writable_null,
        nullable: setting.nullable,
        writable_null: setting.writable_null,
        readback: setting.readback,
        no_readback: !setting.readback,
        value: map_value(state.at(path)),
        unit: setting.unit.as_ref().map(unit_text),
        min: single_bound(&setting.min),
        max: single_bound(&setting.max),
        step: single_bound(&setting.step),
        precision: single_bound(&setting.precision),
        max_len: setting.max_len,
        ascii: setting.ascii,
        values: setting.values.clone(),
        writable_values: setting.writable.clone(),
        components: component_views(setting),
        pending: state.pending.get(path).cloned(),
        unread: state.unread.iter().any(|p| p == path),
        asleep_behavior: setting
            .asleep
            .as_ref()
            .map(map_asleep)
            .unwrap_or(AsleepKind::Unknown),
        requires: requirement_views(desc, &setting.requires, state),
        settle_ms: setting.settle_ms,
        live: setting.live.clone(),
        warnings: setting.warning.iter().map(warning_text).collect(),
    }
}

pub fn action_views(desc: &Description, state: &ProtoState) -> BTreeMap<String, ActionView> {
    desc.actions
        .iter()
        .map(|(name, action)| (name.clone(), action_view(desc, name, action, state)))
        .collect()
}

fn action_view(desc: &Description, name: &str, action: &Action, state: &ProtoState) -> ActionView {
    let params = action
        .params
        .iter()
        .map(|(param, setting)| {
            (
                param.clone(),
                ParamView {
                    name: param.clone(),
                    label: setting.label.clone(),
                    kind: map_kind(&setting.kind),
                    min: single_bound(&setting.min),
                    max: single_bound(&setting.max),
                    step: single_bound(&setting.step),
                    precision: single_bound(&setting.precision),
                    unit: setting.unit.as_ref().map(unit_text),
                    values: setting.values.clone(),
                    writable_values: setting.writable.clone(),
                    components: component_views(setting),
                    max_len: setting.max_len,
                    ascii: setting.ascii,
                    nullable: setting.nullable,
                    writable_null: setting.writable_null,
                    optional: setting.optional,
                },
            )
        })
        .collect();
    ActionView {
        name: name.to_string(),
        label: action.label.clone(),
        params,
        asleep: map_asleep(&action.asleep),
        requires: requirement_views(desc, &action.requires, state),
        warning: action.warning.iter().map(warning_text).collect(),
    }
}

fn selected_device_id(
    devices: &[Device],
    states: &BTreeMap<String, obsbot_proto::RevState>,
) -> Option<String> {
    devices
        .iter()
        .find(|d| d.available && states.contains_key(&d.id))
        .or_else(|| devices.iter().find(|d| states.contains_key(&d.id)))
        .or_else(|| devices.first())
        .map(|d| d.id.clone())
}

impl State {
    pub fn apply_hello(&mut self, hello: &HelloOk) {
        self.connection = ConnectionState::Connected;
        self.daemon_version = Some(hello.daemon.clone());
        self.error = None;
        self.devices = hello.devices.clone();
        let Some(id) = selected_device_id(&hello.devices, &hello.states) else {
            self.clear_selected();
            self.last_event = "no devices".into();
            return;
        };
        self.select_device(&id);
        if let Some(rev_state) = hello.states.get(&id) {
            self.apply_proto_state(rev_state.rev, &rev_state.state);
        }
        self.last_event = "connected".into();
        let devices = self.devices.len();
        let event = format!("connected: {devices} device(s)");
        self.record_event(event);
    }

    pub fn apply_devices(&mut self, devices: &[Device]) {
        self.devices = devices.to_vec();
        let Some(current) = self.device_id.clone() else {
            return;
        };
        if let Some(device) = devices.iter().find(|d| d.id == current) {
            self.device = Some(device.clone());
            self.description = Some(device.description.clone());
            self.refresh_views();
            self.observe_restart_state();
            return;
        }
        self.clear_selected();
        self.error = Some("device changed or removed; stale values cleared".into());
        self.last_event = "device changed".into();
        self.record_event("device removed or changed");
    }

    pub fn apply_state(&mut self, device: &str, rev: u64, state: &ProtoState) {
        if self.device_id.as_deref().is_some_and(|id| id != device) {
            return;
        }
        if self.device_id.is_none() {
            return;
        }
        let changes = self.state_changes(state);
        self.apply_proto_state(rev, state);
        self.observe_restart_state();
        self.last_event = format!("state rev {rev}");
        self.record_event(format!("state rev {rev}: {changes}"));
    }

    fn state_changes(&self, state: &ProtoState) -> String {
        let old = self.raw_state.as_ref();
        let mut changed: Vec<String> = Vec::new();
        for path in self.fields.keys() {
            let before = old.and_then(|state| state.at(path));
            let after = state.at(path);
            if before != after {
                changed.push(path.clone());
            }
        }
        if old.is_some_and(|old| old.pending != state.pending) {
            changed.push(format!("pending({})", state.pending.len()));
        }
        if old.is_some_and(|old| {
            let mut old_unread = old.unread.clone();
            old_unread.sort();
            let mut new_unread = state.unread.clone();
            new_unread.sort();
            old_unread != new_unread
        }) {
            changed.push(format!("unread({})", state.unread.len()));
        }
        if old.is_some_and(|old| old.available != state.available) {
            changed.push(format!("available({})", state.available));
        }
        if changed.is_empty() {
            return "no described change".into();
        }
        let extra = changed.len().saturating_sub(8);
        changed.truncate(8);
        let mut text = changed.join(", ");
        if extra > 0 {
            text.push_str(&format!(" +{extra} more"));
        }
        text
    }

    pub fn disconnected(&mut self, message: &str) {
        self.connection = ConnectionState::Disconnected(message.to_string());
        self.clear_selected();
        self.last_event = "daemon disconnected".into();
        self.error = Some(message.to_string());
        self.record_event(format!("disconnected: {message}"));
    }

    pub fn disconnected_without_message(&mut self) {
        self.connection = ConnectionState::Disconnected("daemon unavailable".into());
        self.clear_selected();
        self.last_event = "daemon disconnected".into();
        self.error = Some("daemon unavailable".into());
    }

    pub fn clear_selected(&mut self) {
        self.camera_check_abort_disconnected();
        self.cancel_card_flows();
        self.card_recall = None;
        self.card_command_pending = None;
        self.card_outcomes.clear();
        self.last_card_outcome = None;
        self.card_modes.clear();
        self.card_pictures.clear();
        let preserved_effects = std::mem::take(&mut self.pending_effects);
        self.device = None;
        self.description = None;
        self.device_id = None;
        self.rev = None;
        self.raw_state = None;
        self.fields.clear();
        self.actions.clear();
        self.available = false;
        self.asleep = false;
        self.on_air = false;
        self.on_air_apps.clear();
        self.pending.clear();
        self.unread.clear();
        self.last_command = None;
        self.command_in_flight = None;
        self.restart_wait = None;
        self.pan = None;
        self.tilt = None;
        self.tracking = None;
        self.tracking_modes.clear();
        self.brightness_draft = None;
        self.exposure_draft = None;
        self.drag = None;
        self.gimbal_target = None;
        self.gimbal_turn_speeds = None;
        self.last_turn_speeds = None;
        self.panels = crate::panels::panel_defs(None);
        self.panel_index = self.panel_index.min(self.panels.len().saturating_sub(1));
        self.panel_setting_paths.clear();
        self.panel_action_names.clear();
        self.field_drafts.clear();
        self.action_drafts.clear();
        self.clear_session_undo();
        self.preview_stop_plan = None;
        self.pending_effects = preserved_effects;
        self.modal = None;
        self.scroll = 0.0;
        self.scroll_max = 0.0;
        self.overlay.reset_for_device();
    }

    pub fn select_device(&mut self, id: &str) {
        let device = self.devices.iter().find(|d| d.id == id).cloned();
        let Some(device) = device else {
            self.clear_selected();
            return;
        };
        if self
            .device_id
            .as_deref()
            .is_some_and(|current| current != id)
        {
            self.camera_check_abort_disconnected();
            self.reset_card_state_for_device_change();
            self.clear_session_undo();
            self.field_drafts.clear();
            self.action_drafts.clear();
            self.events.clear();
            self.last_command = None;
            self.command_in_flight = None;
            self.restart_wait = None;
            self.preview_stop_plan = None;
            self.overlay.reset_for_device();
        }
        self.device_id = Some(device.id.clone());
        self.description = Some(device.description.clone());
        self.device = Some(device);
        self.refresh_views();
    }

    pub(super) fn apply_proto_state(&mut self, rev: u64, state: &ProtoState) {
        self.rev = Some(rev);
        self.raw_state = Some(state.clone());
        self.refresh_views();
    }

    pub(super) fn refresh_views(&mut self) {
        let Some(desc) = self.description.clone() else {
            self.fields.clear();
            self.actions.clear();
            self.panels = crate::panels::panel_defs(None);
            self.panel_index = self.panel_index.min(self.panels.len().saturating_sub(1));
            self.panel_setting_paths.clear();
            self.panel_action_names.clear();
            return;
        };
        let state = self
            .raw_state
            .clone()
            .unwrap_or_else(|| ProtoState::new(false));
        self.fields = field_views(&desc, &state);
        self.actions = action_views(&desc, &state);
        self.panels = crate::panels::panel_defs(Some(&desc));
        self.refresh_panel_lists();
        self.drop_stale_drafts();
        self.prune_card_outcomes();
        self.available = self.device.as_ref().is_some_and(|d| d.available) && state.available;
        self.asleep = state.at("asleep").and_then(Value::as_bool).unwrap_or(false);
        self.on_air = state
            .at("on_air.active")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.on_air_apps = state
            .at("on_air.apps")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("name").and_then(Value::as_str).map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        self.pending = state.pending.keys().cloned().collect();
        self.unread = state.unread.iter().cloned().collect();
        self.pan = self
            .field("gimbal.pan")
            .and_then(FieldView::number)
            .map(|x| x as f32);
        self.tilt = self
            .field("gimbal.tilt")
            .and_then(FieldView::number)
            .map(|x| x as f32);
        self.tracking = self
            .field("tracking.mode")
            .and_then(FieldView::text_value)
            .map(str::to_string);
        self.tracking_modes = self
            .field("tracking.mode")
            .map(|field| {
                if field.writable_values.is_empty() {
                    field.values.clone()
                } else {
                    field.writable_values.clone()
                }
            })
            .unwrap_or_default();
        if let Some(draft) = self.brightness_draft
            && self
                .field("image.brightness")
                .and_then(FieldView::number)
                .is_some_and(|actual| (actual - draft).abs() < 1e-9)
        {
            self.brightness_draft = None;
        }
        if let Some(draft) = self.exposure_draft
            && self
                .field("exposure.time")
                .and_then(FieldView::number)
                .is_some_and(|actual| (actual - draft).abs() < 1e-9)
        {
            self.exposure_draft = None;
        }
        if !self.is_connected() {
            self.drag = None;
            self.gimbal_target = None;
            self.gimbal_turn_speeds = None;
        }
        self.overlay_sync_readback();
    }
}
