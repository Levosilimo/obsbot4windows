use crate::binding::{FieldKind, FieldView, format_json_value};
use crate::editor::ModalState;
use crate::model::{Effect, Hit, State, UiCommand};
use obsbot_proto::values::number;
use serde_json::Value;
use std::collections::BTreeMap;

mod actions;
mod disable;
mod fields;
mod hit;
mod input;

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
    let step = precision
        .filter(|precision| *precision > 0.0)
        .map_or(step, |precision| step.max(precision));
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

#[cfg(test)]
mod tests {
    use super::stepped_value;

    #[test]
    fn stepping_never_rounds_back_to_the_same_value() {
        assert_eq!(
            stepped_value(2.0, 1, Some(1.0), Some(3.0), None, Some(0.1)),
            2.1
        );
        assert_eq!(
            stepped_value(2.0, -1, Some(1.0), Some(3.0), None, Some(0.1)),
            1.9
        );
        assert_eq!(
            stepped_value(4.0, -1, Some(1.0), Some(4.0), None, Some(0.1)),
            3.9
        );
        assert_eq!(
            stepped_value(0.5, 1, Some(0.0), Some(1.0), None, Some(0.01)),
            0.51
        );
        assert_eq!(
            stepped_value(0.33, 1, Some(0.0), Some(1.0), None, Some(0.01)),
            0.34
        );
    }
}
