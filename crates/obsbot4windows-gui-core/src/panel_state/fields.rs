use super::*;

impl State {
    pub(super) fn toggle_field(&mut self, index: usize) -> Vec<Effect> {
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

    pub(super) fn choose_field(&mut self, index: usize, option: usize) -> Vec<Effect> {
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

    pub(super) fn step_field(&mut self, index: usize, direction: i8) -> Vec<Effect> {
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

    pub(super) fn apply_field(&mut self, index: usize) -> Vec<Effect> {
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

    pub(super) fn clear_field(&mut self, index: usize) -> Vec<Effect> {
        let Some(path) = self.current_setting_path(index).map(str::to_string) else {
            return vec![Effect::Redraw];
        };
        self.field_drafts.insert(path.clone(), Value::Null);
        self.last_event = format!("{path} draft null");
        vec![Effect::Redraw]
    }
}
