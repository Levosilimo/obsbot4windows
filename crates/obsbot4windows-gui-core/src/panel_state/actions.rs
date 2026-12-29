use super::*;

impl State {
    pub(super) fn run_action_index(&mut self, index: usize) -> Vec<Effect> {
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
        if action == "sleep.background.upload" || action == "sleep.background.download" {
            return vec![Effect::ChooseSleepBackground {
                upload: action == "sleep.background.upload",
            }];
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

    pub fn sleep_background_command(&mut self, upload: bool, path: &str) -> Vec<Effect> {
        let action = if upload {
            "sleep.background.upload"
        } else {
            "sleep.background.download"
        };
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        self.run_action(action, serde_json::json!({"path": path, "slot": 0}), true)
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

    pub(super) fn choose_action_param(
        &mut self,
        index: usize,
        param: usize,
        option: usize,
    ) -> Vec<Effect> {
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

    pub(super) fn step_action_param(
        &mut self,
        index: usize,
        param: usize,
        direction: i8,
    ) -> Vec<Effect> {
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

    pub(super) fn clear_action_param(&mut self, index: usize, param: usize) -> Vec<Effect> {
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

    pub(super) fn confirm_modal(&mut self) -> Vec<Effect> {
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

    pub(super) fn cancel_modal(&mut self) -> Vec<Effect> {
        self.modal = None;
        self.cancel_card_flows();
        self.restore_focus();
        vec![Effect::Redraw]
    }
}
