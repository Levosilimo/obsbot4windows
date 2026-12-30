use crate::binding::{ComponentView, FieldKind, FieldView, ParamView};
use crate::model::{Effect, Hit};
use obsbot_proto::values::{number, rounded};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum EditorTarget {
    Setting { path: String },
    Param { action: String, param: String },
    Params { action: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditorField {
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub precision: Option<f64>,
    pub unit: Option<String>,
    pub choices: Vec<String>,
    pub max_len: Option<u32>,
    pub ascii: bool,
    pub optional: bool,
    pub nullable: bool,
    pub text: String,
    pub caret: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditorState {
    pub title: String,
    pub message: String,
    pub target: EditorTarget,
    pub fields: Vec<EditorField>,
    pub focus: usize,
    pub error: Option<String>,
    pub scroll: f32,
    pub scroll_max: f32,
    pub scroll_focus: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ModalState {
    Confirm {
        title: String,
        message: String,
        details: Vec<String>,
        confirm_label: String,
        danger: bool,
        action: String,
        params: Value,
        undo: Option<(String, Value)>,
        camera_check: bool,
    },
    Editor(EditorState),
    ProfileImport(crate::profile::ProfileImportState),
}

impl EditorField {
    fn from_component(
        component: &ComponentView,
        kind: FieldKind,
        optional: bool,
        nullable: bool,
        text: String,
    ) -> Self {
        Self {
            key: component.key.clone(),
            label: component.label.clone(),
            kind,
            min: component.min,
            max: component.max,
            step: component.step,
            precision: component.precision,
            unit: component.unit.clone(),
            choices: Vec::new(),
            max_len: None,
            ascii: false,
            optional,
            nullable,
            text,
            caret: 0,
        }
    }

    pub fn caret_chars(&self) -> usize {
        self.text.chars().count().min(self.caret)
    }

    pub fn insert_char(&mut self, ch: char) {
        if !ch.is_control() {
            let index = self.byte_index();
            self.text.insert(index, ch);
            self.caret = self.caret_chars() + 1;
        }
    }

    pub fn insert_text(&mut self, text: &str) {
        for ch in text.chars() {
            if !ch.is_control() {
                self.insert_char(ch);
            }
        }
    }

    pub fn backspace(&mut self) {
        if self.caret == 0 {
            return;
        }
        let index = self.byte_index();
        let previous = self.text[..index]
            .char_indices()
            .next_back()
            .map(|(offset, _)| offset)
            .unwrap_or(index);
        self.text.replace_range(previous..index, "");
        self.caret -= 1;
    }

    pub fn delete(&mut self) {
        let index = self.byte_index();
        if index >= self.text.len() {
            return;
        }
        let next = self.text[index..]
            .char_indices()
            .nth(1)
            .map(|(offset, _)| index + offset)
            .unwrap_or(self.text.len());
        self.text.replace_range(index..next, "");
    }

    pub fn move_left(&mut self) {
        self.caret = self.caret.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        self.caret = (self.caret + 1).min(self.text.chars().count());
    }

    pub fn home(&mut self) {
        self.caret = 0;
    }

    pub fn end(&mut self) {
        self.caret = self.text.chars().count();
    }

    fn byte_index(&self) -> usize {
        let count = self.caret_chars();
        self.text
            .char_indices()
            .nth(count)
            .map(|(offset, _)| offset)
            .unwrap_or(self.text.len())
    }
}

impl EditorState {
    pub fn for_field(field: &FieldView) -> Self {
        let fields = if field.components.is_empty() {
            vec![EditorField {
                key: field.path.clone(),
                label: field.label.clone(),
                kind: field.kind,
                min: field.min,
                max: field.max,
                step: field.step,
                precision: field.precision,
                unit: field.unit.clone(),
                choices: if !field.writable_values.is_empty() {
                    field.writable_values.clone()
                } else {
                    field.values.clone()
                },
                max_len: field.max_len,
                ascii: field.ascii,
                optional: false,
                nullable: field.nullable || field.writable_null,
                text: raw_field_text(field),
                caret: 0,
            }]
        } else {
            field
                .components
                .iter()
                .map(|component| {
                    let text = component_current_text(field, &component.key);
                    EditorField::from_component(
                        component,
                        FieldKind::Number,
                        false,
                        field.nullable || field.writable_null,
                        text,
                    )
                })
                .collect()
        };
        let mut state = Self {
            title: field.label.clone(),
            message: format!("Edit {} ({})", field.label, field.path),
            target: EditorTarget::Setting {
                path: field.path.clone(),
            },
            fields,
            focus: 0,
            error: None,
            scroll: 0.0,
            scroll_max: 0.0,
            scroll_focus: None,
        };
        state.place_carets();
        state
    }

    pub fn for_param(action: &str, param: &ParamView) -> Self {
        let fields = if param.components.is_empty() {
            vec![EditorField {
                key: param.name.clone(),
                label: param.label.clone(),
                kind: param.kind,
                min: param.min,
                max: param.max,
                step: param.step,
                precision: param.precision,
                unit: param.unit.clone(),
                choices: if !param.writable_values.is_empty() {
                    param.writable_values.clone()
                } else {
                    param.values.clone()
                },
                max_len: param.max_len,
                ascii: param.ascii,
                optional: param.optional,
                nullable: param.nullable || param.writable_null,
                text: String::new(),
                caret: 0,
            }]
        } else {
            param
                .components
                .iter()
                .map(|component| {
                    EditorField::from_component(
                        component,
                        FieldKind::Number,
                        param.optional,
                        param.nullable || param.writable_null,
                        String::new(),
                    )
                })
                .collect()
        };
        let mut state = Self {
            title: param.label.clone(),
            message: format!("{} for {action}", param.label),
            target: EditorTarget::Param {
                action: action.to_string(),
                param: param.name.clone(),
            },
            fields,
            focus: 0,
            error: None,
            scroll: 0.0,
            scroll_max: 0.0,
            scroll_focus: None,
        };
        state.place_carets();
        state
    }

    pub fn for_params<'a>(
        action: &str,
        params: impl Iterator<Item = (&'a str, &'a ParamView)>,
        title: &str,
        message: &str,
    ) -> Self {
        let fields = params
            .map(|(name, param)| {
                let text = String::new();
                if param.components.is_empty() {
                    EditorField {
                        key: name.to_string(),
                        label: param.label.clone(),
                        kind: param.kind,
                        min: param.min,
                        max: param.max,
                        step: param.step,
                        precision: param.precision,
                        unit: param.unit.clone(),
                        choices: if !param.writable_values.is_empty() {
                            param.writable_values.clone()
                        } else {
                            param.values.clone()
                        },
                        max_len: param.max_len,
                        ascii: param.ascii,
                        optional: param.optional,
                        nullable: param.nullable || param.writable_null,
                        text,
                        caret: 0,
                    }
                } else {
                    EditorField::from_component(
                        &param.components[0],
                        FieldKind::Number,
                        param.optional,
                        param.nullable || param.writable_null,
                        text,
                    )
                }
            })
            .collect();
        Self {
            title: title.into(),
            message: message.into(),
            target: EditorTarget::Params {
                action: action.to_string(),
            },
            fields,
            focus: 0,
            error: None,
            scroll: 0.0,
            scroll_max: 0.0,
            scroll_focus: None,
        }
    }

    fn place_carets(&mut self) {
        for field in &mut self.fields {
            field.caret = field.text.chars().count();
        }
    }

    pub fn focused(&self) -> Option<&EditorField> {
        self.fields.get(self.focus)
    }

    pub fn focused_mut(&mut self) -> Option<&mut EditorField> {
        self.fields.get_mut(self.focus)
    }

    pub fn focus_next(&mut self, backwards: bool) {
        if self.fields.is_empty() {
            return;
        }
        if backwards {
            self.focus = if self.focus == 0 {
                self.fields.len() - 1
            } else {
                self.focus - 1
            };
        } else {
            self.focus = (self.focus + 1) % self.fields.len();
        }
    }

    pub fn build(&self) -> Result<Option<Value>, String> {
        match self.target {
            EditorTarget::Setting { .. } => self.build_value(false),
            EditorTarget::Param { .. } | EditorTarget::Params { .. } => {
                let all_blank = self.fields.iter().all(|field| field.text.trim().is_empty());
                if all_blank && self.fields.iter().any(|field| field.optional) {
                    return Ok(None);
                }
                self.build_value(false)
            }
        }
    }

    fn build_value(&self, _optional: bool) -> Result<Option<Value>, String> {
        if self.fields.is_empty() {
            return Ok(None);
        }
        if self.fields.len() == 1 {
            let field = &self.fields[0];
            let value = parse_editor_field(field)?;
            return Ok(Some(value));
        }
        let mut map = Map::new();
        let mut any_value = false;
        for field in &self.fields {
            let trimmed = field.text.trim();
            if trimmed.is_empty() {
                if field.optional {
                    continue;
                }
                return Err(format!("{} is required", field.label));
            }
            let parsed = parse_editor_field(field)?;
            if !parsed.is_null() {
                any_value = true;
            }
            map.insert(field.key.clone(), parsed);
        }
        if map.is_empty() && !any_value && self.fields.iter().any(|field| field.optional) {
            return Ok(None);
        }
        Ok(Some(Value::Object(map)))
    }
}

fn raw_field_text(field: &FieldView) -> String {
    match &field.value {
        crate::binding::FieldValue::Missing => String::new(),
        crate::binding::FieldValue::Null => String::new(),
        crate::binding::FieldValue::Bool(value) => value.to_string(),
        crate::binding::FieldValue::Number(value) => format_number(*value, field.precision),
        crate::binding::FieldValue::Text(text) => text.clone(),
        crate::binding::FieldValue::Complex(text) => text.clone(),
    }
}

fn component_current_text(field: &FieldView, key: &str) -> String {
    if let Ok(value) = serde_json::from_str::<Value>(match &field.value {
        crate::binding::FieldValue::Complex(text) => text.as_str(),
        _ => "",
    }) && let Some(number) = value.get(key).and_then(Value::as_f64)
    {
        let precision = field
            .components
            .iter()
            .find(|component| component.key == key)
            .and_then(|component| component.precision);
        return format_number(number, precision);
    }
    String::new()
}

fn format_number(value: f64, precision: Option<f64>) -> String {
    if let Some(precision) = precision {
        let rounded_value = rounded(value, precision);
        return rounded_value
            .as_f64()
            .map(|number| format!("{number}"))
            .unwrap_or_else(|| rounded_value.to_string());
    }
    let text = format!("{value}");
    text.strip_suffix(".0").map(str::to_string).unwrap_or(text)
}

fn parse_editor_field(field: &EditorField) -> Result<Value, String> {
    let trimmed = field.text.trim();
    if trimmed.is_empty() {
        if field.nullable {
            return Ok(Value::Null);
        }
        return Err(format!("{} is required", field.label));
    }
    let lowered = trimmed.to_ascii_lowercase();
    if matches!(lowered.as_str(), "null" | "not set") && field.nullable {
        return Ok(Value::Null);
    }
    match field.kind {
        FieldKind::String => {
            if field.ascii && !trimmed.chars().all(|ch| (' '..='~').contains(&ch)) {
                return Err(format!("{} must be printable ASCII", field.label));
            }
            if let Some(max_len) = field.max_len
                && trimmed.chars().count() > max_len as usize
            {
                return Err(format!(
                    "{} must be at most {max_len} characters",
                    field.label
                ));
            }
            if field.max_len.is_some() && trimmed.is_empty() {
                return Err(format!("{} cannot be empty", field.label));
            }
            Ok(Value::String(trimmed.to_string()))
        }
        FieldKind::Number
        | FieldKind::Range
        | FieldKind::Pose
        | FieldKind::Point
        | FieldKind::Box => {
            let value: f64 = trimmed
                .parse()
                .map_err(|_| format!("{} must be a number", field.label))?;
            if !value.is_finite() {
                return Err(format!("{} must be finite", field.label));
            }
            if let Some(min) = field.min
                && value < min
            {
                return Err(format!("{} must be at least {min}", field.label));
            }
            if let Some(max) = field.max
                && value > max
            {
                return Err(format!("{} must be at most {max}", field.label));
            }
            if field.step.is_some() {
                return Ok(rounded_editor(value, field.precision));
            }
            Ok(number(value))
        }
        FieldKind::Bool => match lowered.as_str() {
            "true" | "on" | "1" => Ok(Value::Bool(true)),
            "false" | "off" | "0" => Ok(Value::Bool(false)),
            _ => Err(format!("{} must be on or off", field.label)),
        },
        _ => Ok(Value::String(trimmed.to_string())),
    }
}

fn rounded_editor(value: f64, precision: Option<f64>) -> Value {
    if let Some(precision) = precision {
        rounded(value, precision)
    } else {
        number(value)
    }
}

pub fn parse_setting_draft(field: &FieldView, value: &Value) -> Result<Value, String> {
    match field.kind {
        FieldKind::Number => {
            let number = value
                .as_f64()
                .ok_or_else(|| format!("{} must be a number", field.label))?;
            validate_number(&field.label, number, field.min, field.max)?;
            Ok(rounded(number, field.precision.unwrap_or(1.0)))
        }
        FieldKind::String => {
            let text = value
                .as_str()
                .ok_or_else(|| format!("{} must be text", field.label))?;
            if field.ascii && !text.chars().all(|ch| (' '..='~').contains(&ch)) {
                return Err(format!("{} must be printable ASCII", field.label));
            }
            if let Some(max_len) = field.max_len
                && text.chars().count() > max_len as usize
            {
                return Err(format!(
                    "{} must be at most {max_len} characters",
                    field.label
                ));
            }
            Ok(Value::String(text.to_string()))
        }
        _ => Ok(value.clone()),
    }
}

fn validate_number(
    label: &str,
    value: f64,
    min: Option<f64>,
    max: Option<f64>,
) -> Result<(), String> {
    if !value.is_finite() {
        return Err(format!("{label} must be finite"));
    }
    if let Some(min) = min
        && value < min - 1e-9
    {
        return Err(format!("{label} must be at least {min}"));
    }
    if let Some(max) = max
        && value > max + 1e-9
    {
        return Err(format!("{label} must be at most {max}"));
    }
    Ok(())
}

pub fn build_action_params(
    action: &str,
    params: &BTreeMap<String, Value>,
    views: &BTreeMap<String, ParamView>,
) -> Result<Value, String> {
    let mut object = Map::new();
    for (name, param) in views {
        match params.get(name) {
            Some(Value::Null) => {
                if param.nullable || param.writable_null {
                    object.insert(name.clone(), Value::Null);
                } else if !param.optional {
                    return Err(format!("{} is required", param.label));
                }
            }
            Some(value) => {
                let validated = validate_param(param, value)?;
                object.insert(name.clone(), validated);
            }
            None => {
                if !param.optional {
                    return Err(format!("{} is required", param.label));
                }
            }
        }
    }
    if let Some(existing) = params.get("_extra") {
        let _ = existing;
    }
    let _ = action;
    Ok(Value::Object(object))
}

fn validate_param(param: &ParamView, value: &Value) -> Result<Value, String> {
    match param.kind {
        FieldKind::Bool => value
            .as_bool()
            .map(Value::Bool)
            .ok_or_else(|| format!("{} must be on or off", param.label)),
        FieldKind::Enum => {
            let text = value
                .as_str()
                .ok_or_else(|| format!("{} must be one of the listed values", param.label))?;
            let allowed = if param.writable_values.is_empty() {
                &param.values
            } else {
                &param.writable_values
            };
            if allowed.is_empty() || allowed.iter().any(|item| item == text) {
                Ok(Value::String(text.to_string()))
            } else {
                Err(format!(
                    "{} must be one of {}",
                    param.label,
                    allowed.join(", ")
                ))
            }
        }
        FieldKind::String => {
            let text = value
                .as_str()
                .ok_or_else(|| format!("{} must be text", param.label))?;
            if param.ascii && !text.chars().all(|ch| (' '..='~').contains(&ch)) {
                return Err(format!("{} must be printable ASCII", param.label));
            }
            if let Some(max_len) = param.max_len
                && text.chars().count() > max_len as usize
            {
                return Err(format!(
                    "{} must be at most {max_len} characters",
                    param.label
                ));
            }
            Ok(Value::String(text.to_string()))
        }
        FieldKind::Number => {
            let numeric = value
                .as_f64()
                .ok_or_else(|| format!("{} must be a number", param.label))?;
            validate_number(&param.label, numeric, param.min, param.max)?;
            let number_value = if let Some(precision) = param.precision {
                rounded(numeric, precision)
            } else {
                number(numeric)
            };
            Ok(number_value)
        }
        FieldKind::Range | FieldKind::Pose | FieldKind::Point | FieldKind::Box => {
            let object = value
                .as_object()
                .ok_or_else(|| format!("{} must be an object", param.label))?;
            let mut result = Map::new();
            for component in &param.components {
                let raw = object
                    .get(&component.key)
                    .and_then(Value::as_f64)
                    .ok_or_else(|| format!("{} {} is required", param.label, component.label))?;
                validate_number(
                    &format!("{} {}", param.label, component.label),
                    raw,
                    component.min,
                    component.max,
                )?;
                let rounded_value = if let Some(precision) = component.precision {
                    rounded(raw, precision)
                } else {
                    number(raw)
                };
                result.insert(component.key.clone(), rounded_value);
            }
            Ok(Value::Object(result))
        }
        _ => Ok(value.clone()),
    }
}

impl crate::model::State {
    pub(crate) fn modal_choice(&mut self, index: usize, option: usize) -> Vec<Effect> {
        let Some(ModalState::Editor(editor)) = self.modal.as_mut() else {
            return vec![Effect::Redraw];
        };
        if !matches!(editor.target, EditorTarget::Params { .. }) {
            return vec![Effect::Redraw];
        }
        let Some(field) = editor.fields.get_mut(index) else {
            return vec![Effect::Redraw];
        };
        let text = match field.kind {
            crate::binding::FieldKind::Bool if field.key == "clear" => {
                if option == usize::MAX {
                    String::new()
                } else {
                    "on".to_string()
                }
            }
            crate::binding::FieldKind::Bool => match option {
                0 => "on".to_string(),
                1 => "off".to_string(),
                _ => String::new(),
            },
            crate::binding::FieldKind::Enum => {
                if option == usize::MAX {
                    String::new()
                } else {
                    field.choices.get(option).cloned().unwrap_or_default()
                }
            }
            _ => return vec![Effect::Redraw],
        };
        field.text = text;
        field.caret = field.text.chars().count();
        editor.focus = index;
        editor.scroll_focus = Some(index);
        editor.error = None;
        self.focus = Some(Hit::ModalField(index));
        self.focus_visible = true;
        vec![Effect::Redraw]
    }

    pub(crate) fn modal_clear_field(&mut self, index: usize) -> Vec<Effect> {
        let Some(ModalState::Editor(editor)) = self.modal.as_mut() else {
            return vec![Effect::Redraw];
        };
        if !matches!(editor.target, EditorTarget::Params { .. }) {
            return vec![Effect::Redraw];
        }
        let Some(field) = editor.fields.get_mut(index) else {
            return vec![Effect::Redraw];
        };
        if field.optional || field.nullable {
            field.text.clear();
            field.caret = 0;
            editor.focus = index;
            editor.error = None;
            self.focus = Some(Hit::ModalField(index));
            self.focus_visible = true;
        }
        vec![Effect::Redraw]
    }

    pub(crate) fn modal_step(&mut self, index: usize, direction: i8) -> Vec<Effect> {
        let Some(ModalState::Editor(editor)) = self.modal.as_mut() else {
            return vec![Effect::Redraw];
        };
        if !matches!(editor.target, EditorTarget::Params { .. }) {
            return vec![Effect::Redraw];
        }
        let Some(field) = editor.fields.get_mut(index) else {
            return vec![Effect::Redraw];
        };
        if field.kind != crate::binding::FieldKind::Number {
            return vec![Effect::Redraw];
        }
        let step = field.step.unwrap_or(1.0);
        let current = field.text.trim().parse::<f64>().ok();
        let next = match current {
            Some(value) => value + f64::from(direction) * step,
            None if direction > 0 => field.min.unwrap_or(0.0),
            None => field.max.unwrap_or(0.0),
        };
        let mut next = next;
        if let Some(min) = field.min {
            next = next.max(min);
        }
        if let Some(max) = field.max {
            next = next.min(max);
        }
        field.text = format_number(next, field.precision);
        field.caret = field.text.chars().count();
        editor.focus = index;
        editor.scroll_focus = Some(index);
        editor.error = None;
        self.focus = Some(Hit::ModalField(index));
        self.focus_visible = true;
        vec![Effect::Redraw]
    }

    pub(crate) fn modal_cycle_choice(&mut self, index: usize, direction: i8) -> Vec<Effect> {
        let Some(ModalState::Editor(editor)) = self.modal.as_ref() else {
            return vec![Effect::Redraw];
        };
        let Some(field) = editor.fields.get(index) else {
            return vec![Effect::Redraw];
        };
        let options: Vec<String> = match field.kind {
            crate::binding::FieldKind::Enum => field.choices.clone(),
            crate::binding::FieldKind::Bool if field.key == "clear" => vec!["on".into()],
            crate::binding::FieldKind::Bool => vec!["on".into(), "off".into()],
            _ => return vec![Effect::Redraw],
        };
        let current = if field.text.trim().is_empty() {
            None
        } else if field.kind == crate::binding::FieldKind::Bool && field.key != "clear" {
            match field.text.as_str() {
                "on" | "true" => Some("on"),
                "off" | "false" => Some("off"),
                _ => None,
            }
        } else {
            Some(field.text.as_str())
        };
        let mut options: Vec<Option<String>> = options.into_iter().map(Some).collect();
        if field.optional || field.nullable {
            options.push(None);
        }
        let current_pos = options
            .iter()
            .position(|option| match (option.as_deref(), current) {
                (Some(a), Some(b)) => a == b,
                (None, None) => true,
                _ => false,
            });
        let len = options.len();
        if len == 0 {
            return vec![Effect::Redraw];
        }
        let next_pos = match current_pos {
            Some(pos) => {
                if direction > 0 {
                    (pos + 1) % len
                } else {
                    (pos + len - 1) % len
                }
            }
            None => {
                if direction > 0 {
                    0
                } else {
                    len - 1
                }
            }
        };
        let text = options[next_pos].clone().unwrap_or_default();
        let Some(ModalState::Editor(editor)) = self.modal.as_mut() else {
            return vec![Effect::Redraw];
        };
        if let Some(field) = editor.fields.get_mut(index) {
            field.text = text;
            field.caret = field.text.chars().count();
            editor.focus = index;
            editor.error = None;
            self.focus = Some(Hit::ModalField(index));
            self.focus_visible = true;
        }
        vec![Effect::Redraw]
    }

    fn close_editor_modal(&mut self) {
        self.modal = None;
        self.restore_focus();
    }

    pub fn editor_focus_view(&self) -> Option<(usize, String)> {
        let ModalState::Editor(editor) = self.modal.as_ref()? else {
            return None;
        };
        if self.focus != Some(Hit::ModalField(editor.focus)) {
            return None;
        }
        let field = editor.fields.get(editor.focus)?;
        Some((editor.focus, field.text.clone()))
    }

    pub fn set_editor_text(&mut self, text: String) {
        let Some(ModalState::Editor(editor)) = self.modal.as_mut() else {
            return;
        };
        let Some(field) = editor.fields.get_mut(editor.focus) else {
            return;
        };
        if field.text != text {
            field.text = text;
            field.caret = field.text.chars().count();
            editor.error = None;
            self.focus = Some(Hit::ModalField(editor.focus));
            self.focus_visible = true;
        }
    }

    pub fn open_setting_editor(&mut self, path: &str) -> Vec<Effect> {
        let Some(field) = self.field(path).cloned() else {
            return self.fail_local_public(format!("{path} is unavailable"));
        };
        let mut editor = EditorState::for_field(&field);
        if let Some(draft) = self.field_drafts.get(path).cloned() {
            fill_editor_from_value(&mut editor, &draft);
        }
        self.focus_restore = self.focus;
        self.focus = Some(Hit::ModalField(0));
        self.focus_visible = true;
        self.modal = Some(ModalState::Editor(editor));
        vec![Effect::Redraw]
    }

    pub fn open_param_editor(&mut self, action: &str, param: &str) -> Vec<Effect> {
        let Some(view) = self
            .action(action)
            .and_then(|action| action.params.get(param))
            .cloned()
        else {
            return self.fail_local_public(format!("{action} {param} is unavailable"));
        };
        let mut editor = EditorState::for_param(action, &view);
        if let Some(existing) = self
            .action_drafts
            .get(action)
            .and_then(|draft| draft.get(param))
            .cloned()
        {
            fill_editor_from_value(&mut editor, &existing);
        }
        self.focus_restore = self.focus;
        self.focus = Some(Hit::ModalField(0));
        self.focus_visible = true;
        self.modal = Some(ModalState::Editor(editor));
        vec![Effect::Redraw]
    }

    pub fn open_action_params_editor(&mut self, action: &str) -> Vec<Effect> {
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local_public(format!("{action} is unavailable"));
        };
        const ORDER: [&str; 14] = [
            "mode",
            "tracking_profile",
            "focus_mode",
            "focus_region",
            "exposure_mode",
            "exposure_region",
            "exposure_compensation",
            "white_balance_auto",
            "white_balance_temperature",
            "contrast",
            "saturation",
            "sharpness",
            "hue",
            "clear",
        ];
        let mut editor = EditorState::for_params(
            action,
            ORDER
                .iter()
                .filter_map(|name| view.params.get(*name).map(|p| (*name, p))),
            "Preset recall settings",
            "Set the tracking mode and picture settings applied when this preset is recalled. Blank picture fields are not set.",
        );
        if let Some(existing) = self.action_drafts.get(action).cloned() {
            fill_editor_from_value(&mut editor, &Value::Object(existing.into_iter().collect()));
        }
        self.focus_restore = self.focus;
        self.focus = Some(Hit::ModalField(0));
        self.focus_visible = true;
        self.modal = Some(ModalState::Editor(editor));
        vec![Effect::Redraw]
    }

    pub fn editor_commit(&mut self) -> Vec<Effect> {
        let Some(ModalState::Editor(editor)) = self.modal.clone() else {
            return vec![Effect::Redraw];
        };
        let value = match editor.build() {
            Ok(value) => value,
            Err(message) => {
                if let Some(ModalState::Editor(active)) = self.modal.as_mut() {
                    active.error = Some(message);
                }
                return vec![Effect::Redraw];
            }
        };
        match &editor.target {
            EditorTarget::Setting { path } => match (value, self.field(path).cloned()) {
                (Some(value), Some(field)) => match parse_setting_draft(&field, &value) {
                    Ok(parsed) => {
                        self.field_drafts.insert(path.clone(), parsed);
                        self.close_editor_modal();
                        vec![Effect::Redraw]
                    }
                    Err(message) => {
                        if let Some(ModalState::Editor(active)) = self.modal.as_mut() {
                            active.error = Some(message);
                        }
                        vec![Effect::Redraw]
                    }
                },
                (None, _) => {
                    self.field_drafts.remove(path);
                    self.close_editor_modal();
                    vec![Effect::Redraw]
                }
                (_, None) => {
                    if let Some(ModalState::Editor(active)) = self.modal.as_mut() {
                        active.error = Some(format!("{path} is unavailable"));
                    }
                    vec![Effect::Redraw]
                }
            },
            EditorTarget::Param { action, param } => {
                let Some(view) = self
                    .action(action)
                    .and_then(|action| action.params.get(param))
                    .cloned()
                else {
                    self.close_editor_modal();
                    return vec![Effect::Redraw];
                };
                match value {
                    Some(value) => match build_action_params(
                        action,
                        &{
                            let mut map = BTreeMap::new();
                            map.insert(param.clone(), value);
                            map
                        },
                        &{
                            let mut map = BTreeMap::new();
                            map.insert(param.clone(), view);
                            map
                        },
                    ) {
                        Ok(value) => {
                            let stored = value.get(param).cloned().unwrap_or(Value::Null);
                            self.action_drafts
                                .entry(action.clone())
                                .or_default()
                                .insert(param.clone(), stored);
                            self.close_editor_modal();
                            if let Some(effects) = self.card_editor_committed(action, param) {
                                return effects;
                            }
                            vec![Effect::Redraw]
                        }
                        Err(message) => {
                            if let Some(ModalState::Editor(active)) = self.modal.as_mut() {
                                active.error = Some(message);
                            }
                            vec![Effect::Redraw]
                        }
                    },
                    None => {
                        if let Some(draft) = self.action_drafts.get_mut(action) {
                            draft.remove(param);
                        }
                        self.close_editor_modal();
                        vec![Effect::Redraw]
                    }
                }
            }
            EditorTarget::Params { action } => {
                let Some(view) = self.action(action).cloned() else {
                    self.close_editor_modal();
                    return vec![Effect::Redraw];
                };
                let form: BTreeMap<String, Value> = match value {
                    Some(Value::Object(map)) => map.into_iter().collect(),
                    Some(other) => {
                        if let Some(ModalState::Editor(active)) = self.modal.as_mut() {
                            active.error = Some(format!("expected parameters, got {other}"));
                        }
                        return vec![Effect::Redraw];
                    }
                    None => BTreeMap::new(),
                };
                let previous = self.action_drafts.get(action).cloned().unwrap_or_default();
                let mut drafts = previous.clone();
                for field in &editor.fields {
                    drafts.remove(&field.key);
                }
                for (key, value) in &form {
                    drafts.insert(key.clone(), value.clone());
                }
                match build_action_params(action, &drafts, &view.params) {
                    Ok(value) => {
                        let mut stored = previous;
                        for field in &editor.fields {
                            if let Some(v) = value.get(&field.key) {
                                stored.insert(field.key.clone(), v.clone());
                            } else {
                                stored.remove(&field.key);
                            }
                        }
                        self.action_drafts.insert(action.clone(), stored);
                        self.close_editor_modal();
                        if let Some(effects) = self.card_editor_committed(action, "params") {
                            return effects;
                        }
                        vec![Effect::Redraw]
                    }
                    Err(message) => {
                        self.action_drafts.insert(action.clone(), previous);
                        if let Some(ModalState::Editor(active)) = self.modal.as_mut() {
                            active.error = Some(message);
                        }
                        vec![Effect::Redraw]
                    }
                }
            }
        }
    }

    pub fn editor_cancel(&mut self) -> Vec<Effect> {
        self.close_editor_modal();
        self.cancel_card_flows();
        vec![Effect::Redraw]
    }
}

fn fill_editor_from_value(editor: &mut EditorState, value: &Value) {
    if editor.fields.len() == 1 {
        let field = &mut editor.fields[0];
        field.text = match value {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            Value::Bool(flag) => flag.to_string(),
            Value::Number(number) => format_number(number.as_f64().unwrap_or(0.0), field.precision),
            Value::Object(object) => object
                .get(&field.key)
                .map(|value| match value {
                    Value::Number(number) => {
                        format_number(number.as_f64().unwrap_or(0.0), field.precision)
                    }
                    other => other.to_string(),
                })
                .unwrap_or_default(),
            other => other.to_string(),
        };
        field.caret = field.text.chars().count();
        return;
    }
    if let Value::Object(object) = value {
        for field in &mut editor.fields {
            if let Some(component) = object.get(&field.key) {
                field.text = match component {
                    Value::Number(number) => {
                        format_number(number.as_f64().unwrap_or(0.0), field.precision)
                    }
                    Value::String(text) => text.clone(),
                    Value::Bool(flag) => flag.to_string(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                };
                field.caret = field.text.chars().count();
            }
        }
    }
}
