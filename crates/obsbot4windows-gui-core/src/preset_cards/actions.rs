use crate::editor::ModalState;
use crate::model::{Effect, Hit, UiCommand};
use crate::preset_cards::data::{
    CardKind, CardPose, StoredCard, find_card, next_free_slot, parse_cards,
};
use crate::preset_cards::types::{
    CardCommandPending, CardEditorFlow, CardOutcome, CardOutcomeStatus,
};
use obsbot_proto::values::number;
use serde_json::Value;
use std::collections::BTreeMap;

pub fn outcome_key(kind: CardKind, key: u32) -> String {
    format!("{}:{key}", kind.cache_prefix())
}

pub fn card_mode_key(key: u32) -> String {
    format!("preset:{key}")
}

pub fn picture_summary(params: &Value) -> Option<String> {
    const LABELS: [(&str, &str); 12] = [
        ("tracking_profile", "tracking profile"),
        ("focus_mode", "focus mode"),
        ("focus_region", "focus region"),
        ("exposure_mode", "exposure mode"),
        ("exposure_region", "exposure region"),
        ("exposure_compensation", "exposure compensation"),
        ("white_balance_auto", "automatic white balance"),
        ("white_balance_temperature", "white balance"),
        ("contrast", "contrast"),
        ("saturation", "saturation"),
        ("sharpness", "sharpness"),
        ("hue", "hue"),
    ];
    let mut parts = Vec::new();
    if params.get("clear") == Some(&Value::Bool(true)) {
        parts.push("clear picture settings".to_string());
    }
    for (key, label) in LABELS {
        if let Some(value) = params.get(key) {
            let text = match value {
                Value::Bool(flag) => flag.to_string(),
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            parts.push(format!("{label} {text}"));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

pub fn card_mode_target(
    state: &crate::model::State,
    kind: CardKind,
    card: &StoredCard,
) -> Option<String> {
    card.mode.clone().or_else(|| {
        (kind == CardKind::Preset)
            .then(|| state.card_modes.get(&card_mode_key(card.key)).cloned())
            .flatten()
    })
}

impl crate::model::State {
    pub fn card_thumbnail_gate(&self) -> Option<String> {
        self.preview.snapshot_gate().map(str::to_string)
    }

    pub fn card_hit_disable_reason(&self, hit: Hit) -> Option<String> {
        match hit {
            Hit::CardSaveCurrent(kind) => {
                if self.card_recall.is_some() {
                    return Some("a card action is already running".into());
                }
                self.action_disabled(kind.save_action()).or_else(|| {
                    CardPose::from_state(self)
                        .is_none()
                        .then(|| "live camera pose is unavailable".into())
                })
            }
            Hit::CardRecall(kind, key) => {
                if self.card_recall.is_some() {
                    return Some("a recall is already running".into());
                }
                if find_card(self, kind, key).is_none() {
                    return Some("card is no longer available".into());
                }
                self.action_disabled(kind.recall_action())
            }
            Hit::CardRename(kind, key) => {
                if self.card_recall.is_some() {
                    return Some("a recall is already running".into());
                }
                if find_card(self, kind, key).is_none() {
                    return Some("card is no longer available".into());
                }
                self.action_disabled(kind.rename_action())
            }
            Hit::CardDelete(kind, key) => {
                if self.card_recall.is_some() {
                    return Some("a recall is already running".into());
                }
                if find_card(self, kind, key).is_none() {
                    return Some("card is no longer available".into());
                }
                self.action_disabled(kind.delete_action())
            }
            Hit::CardSetMode(kind, key) => {
                if self.card_recall.is_some() {
                    return Some("a recall is already running".into());
                }
                let Some(action) = kind.set_mode_action() else {
                    return Some("this card has no stored mode".into());
                };
                if find_card(self, kind, key).is_none() {
                    return Some("card is no longer available".into());
                }
                self.action_disabled(action)
            }
            Hit::CardThumbnail(kind, key) => {
                if find_card(self, kind, key).is_none() {
                    return Some("card is no longer available".into());
                }
                self.card_thumbnail_gate()
            }
            Hit::CardClearThumbnails => self
                .card_thumbnails
                .is_empty()
                .then(|| "no cached thumbnails to clear".into()),
            _ => None,
        }
    }

    pub fn activate_card_hit(&mut self, hit: Hit) -> Vec<Effect> {
        match hit {
            Hit::CardSaveCurrent(kind) => self.open_card_save(kind),
            Hit::CardRecall(kind, key) => self.start_card_recall(kind, key),
            Hit::CardRename(kind, key) => self.open_card_rename(kind, key),
            Hit::CardDelete(kind, key) => self.open_card_delete(kind, key),
            Hit::CardSetMode(kind, key) => self.open_card_set_mode(kind, key),
            Hit::CardThumbnail(kind, key) => self.capture_card_thumbnail(kind, key),
            Hit::CardClearThumbnails => self.clear_card_thumbnails(),
            _ => vec![Effect::Redraw],
        }
    }

    pub fn open_card_save(&mut self, kind: CardKind) -> Vec<Effect> {
        let action = kind.save_action();
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        let Some(pose) = CardPose::from_state(self) else {
            return self.fail_local("live camera pose is unavailable".into());
        };
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local(format!("{action} is not supported by this camera"));
        };
        self.action_drafts.remove(action);
        let mut drafts = BTreeMap::new();
        if view.params.contains_key("slot") {
            let slot = next_free_slot(self).unwrap_or(0);
            drafts.insert("slot".into(), number(f64::from(slot)));
        }
        if let Some(mode_param) = view.params.get("mode") {
            let allowed = if mode_param.writable_values.is_empty() {
                &mode_param.values
            } else {
                &mode_param.writable_values
            };
            if let Some(mode) = self.tracking.clone()
                && allowed.iter().any(|value| value == &mode)
            {
                drafts.insert("mode".into(), Value::String(mode));
            }
        }
        drafts.insert("pose".into(), pose.to_value());
        self.action_drafts.insert(action.into(), drafts);
        self.pending_card_editor = Some(CardEditorFlow::Save(kind));
        self.open_param_editor(action, "name")
    }

    pub fn open_card_rename(&mut self, kind: CardKind, key: u32) -> Vec<Effect> {
        let action = kind.rename_action();
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        let Some(card) = find_card(self, kind, key) else {
            return self.fail_local("card is no longer available".into());
        };
        if self.action(action).is_none() {
            return self.fail_local(format!("{action} is not supported by this camera"));
        }
        self.action_drafts.remove(action);
        let mut drafts = BTreeMap::new();
        drafts.insert(kind.key_param().into(), number(f64::from(key)));
        drafts.insert("name".into(), Value::String(card.name.clone()));
        self.action_drafts.insert(action.into(), drafts);
        self.pending_card_editor = Some(CardEditorFlow::Rename { kind, key });
        self.open_param_editor(action, "name")
    }

    pub fn open_card_set_mode(&mut self, kind: CardKind, key: u32) -> Vec<Effect> {
        let Some(action) = kind.set_mode_action() else {
            return self.fail_local("this card has no stored mode".into());
        };
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        if find_card(self, kind, key).is_none() {
            return self.fail_local("card is no longer available".into());
        }
        if self.action(action).is_none() {
            return self.fail_local(format!("{action} is not supported by this camera"));
        }
        self.action_drafts.remove(action);
        let mut drafts = BTreeMap::new();
        drafts.insert(kind.key_param().into(), number(f64::from(key)));
        let mode = self
            .card_modes
            .get(&card_mode_key(key))
            .cloned()
            .unwrap_or_else(|| "keep".into());
        drafts.insert("mode".into(), Value::String(mode));
        self.action_drafts.insert(action.into(), drafts);
        self.pending_card_editor = Some(CardEditorFlow::SetMode { kind, key });
        self.open_action_params_editor(action)
    }

    pub fn open_card_delete(&mut self, kind: CardKind, key: u32) -> Vec<Effect> {
        let action = kind.delete_action();
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        let Some(card) = find_card(self, kind, key) else {
            return self.fail_local("card is no longer available".into());
        };
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local(format!("{action} is not supported by this camera"));
        };
        let mut params = BTreeMap::new();
        params.insert(kind.key_param().into(), number(f64::from(key)));
        let value = match crate::editor::build_action_params(action, &params, &view.params) {
            Ok(value) => value,
            Err(message) => return self.fail_local(message),
        };
        let before_keys = parse_cards(self, kind)
            .cards
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        let pending = CardCommandPending {
            kind,
            action: action.into(),
            key_hint: Some(key),
            name: card.name.clone(),
            target_pose: card.pose,
            target_mode: None,
            before_keys,
            overwrite: true,
            started_ms: self.clock_ms,
            command: UiCommand::Act {
                action: action.into(),
                params: value.clone(),
            },
        };
        self.show_card_confirm(
            format!("Delete {}", kind.singular().to_lowercase()),
            format!(
                "Delete {} \"{}\"?",
                kind.singular().to_lowercase(),
                card.display_name()
            ),
            vec![
                format!("{}: {}", kind.key_param(), key),
                format!("Stored pose: {}", card.pose_text()),
                "This removes the stored card from the camera.".into(),
            ],
            "Delete",
            true,
            pending,
        )
    }

    pub fn card_editor_committed(&mut self, action: &str, param: &str) -> Option<Vec<Effect>> {
        if param != "name" && param != "mode" && param != "params" {
            return None;
        }
        let flow = self.pending_card_editor.clone()?;
        let effects = match flow {
            CardEditorFlow::Save(kind) if action == kind.save_action() && param == "name" => {
                self.pending_card_editor = None;
                self.open_card_save_confirm(kind)
            }
            CardEditorFlow::Rename { kind, key }
                if action == kind.rename_action() && param == "name" =>
            {
                self.pending_card_editor = None;
                self.open_card_rename_confirm(kind, key)
            }
            CardEditorFlow::SetMode { kind, key }
                if kind.set_mode_action() == Some(action)
                    && (param == "mode" || param == "params") =>
            {
                self.pending_card_editor = None;
                self.open_card_set_mode_confirm(kind, key)
            }
            _ => return None,
        };
        Some(effects)
    }

    fn open_card_save_confirm(&mut self, kind: CardKind) -> Vec<Effect> {
        let action = kind.save_action();
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local(format!("{action} is not supported by this camera"));
        };
        let drafts = self.action_form_drafts(action);
        let value = match crate::editor::build_action_params(action, &drafts, &view.params) {
            Ok(value) => value,
            Err(message) => return self.fail_local(message),
        };
        let name = drafts
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let target_pose = value.get("pose").and_then(CardPose::from_value);
        let target_mode = value
            .get("mode")
            .and_then(Value::as_str)
            .map(str::to_string);
        let key_hint = value
            .get(kind.key_param())
            .and_then(Value::as_f64)
            .map(|value| value.max(0.0) as u32);
        let before_keys = parse_cards(self, kind)
            .cards
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        let overwrite = kind == CardKind::Preset
            && key_hint.is_some_and(|key| find_card(self, kind, key).is_some());
        let mut details = Vec::new();
        if let Some(key) = key_hint {
            details.push(format!("{}: {key}", kind.key_param()));
            if let Some(existing) = find_card(self, kind, key) {
                details.push(format!(
                    "Overwrites \"{}\" at {}",
                    existing.display_name(),
                    existing.pose_text()
                ));
            }
        }
        details.push(format!(
            "Name: {}",
            if name.is_empty() {
                "(unnamed)"
            } else {
                name.as_str()
            }
        ));
        if let Some(pose) = target_pose {
            details.push(format!("Pose: {}", pose.summary()));
        }
        if let Some(mode) = &target_mode {
            details.push(format!("Tracking mode on recall: {mode}"));
            details.push("Mode is stored by the camera and cannot be read back.".into());
        }
        let title = format!("Save {}", kind.singular().to_lowercase());
        let message = match key_hint {
            Some(key) => format!(
                "Save current pose as {} {}?",
                kind.singular().to_lowercase(),
                key + 1
            ),
            None => format!("Save {} \"{}\"?", kind.singular().to_lowercase(), name),
        };
        let pending = CardCommandPending {
            kind,
            action: action.into(),
            key_hint,
            name: name.clone(),
            target_pose,
            target_mode,
            before_keys,
            overwrite,
            started_ms: self.clock_ms,
            command: UiCommand::Act {
                action: action.into(),
                params: value.clone(),
            },
        };
        self.show_card_confirm(title, message, details, "Save", overwrite, pending)
    }

    fn open_card_rename_confirm(&mut self, kind: CardKind, key: u32) -> Vec<Effect> {
        let action = kind.rename_action();
        let Some(card) = find_card(self, kind, key) else {
            return self.fail_local("card is no longer available".into());
        };
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local(format!("{action} is not supported by this camera"));
        };
        let drafts = self.action_form_drafts(action);
        let value = match crate::editor::build_action_params(action, &drafts, &view.params) {
            Ok(value) => value,
            Err(message) => return self.fail_local(message),
        };
        let name = drafts
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let before_keys = parse_cards(self, kind)
            .cards
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        let pending = CardCommandPending {
            kind,
            action: action.into(),
            key_hint: Some(key),
            name: name.clone(),
            target_pose: card.pose,
            target_mode: None,
            before_keys,
            overwrite: false,
            started_ms: self.clock_ms,
            command: UiCommand::Act {
                action: action.into(),
                params: value.clone(),
            },
        };
        self.show_card_confirm(
            format!("Rename {}", kind.singular().to_lowercase()),
            format!(
                "Rename {} \"{}\" to \"{}\"?",
                kind.singular().to_lowercase(),
                card.display_name(),
                name
            ),
            vec![
                format!("{}: {key}", kind.key_param()),
                format!(
                    "New name: {}",
                    if name.is_empty() { "(empty)" } else { &name }
                ),
            ],
            "Rename",
            false,
            pending,
        )
    }

    fn open_card_set_mode_confirm(&mut self, kind: CardKind, key: u32) -> Vec<Effect> {
        let Some(action) = kind.set_mode_action() else {
            return self.fail_local("this card has no stored mode".into());
        };
        let Some(card) = find_card(self, kind, key) else {
            return self.fail_local("card is no longer available".into());
        };
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local(format!("{action} is not supported by this camera"));
        };
        let drafts = self.action_form_drafts(action);
        let value = match crate::editor::build_action_params(action, &drafts, &view.params) {
            Ok(value) => value,
            Err(message) => return self.fail_local(message),
        };
        let mode = value
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("keep")
            .to_string();
        let before_keys = parse_cards(self, kind)
            .cards
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        let pending = CardCommandPending {
            kind,
            action: action.into(),
            key_hint: Some(key),
            name: card.name.clone(),
            target_pose: card.pose,
            target_mode: Some(mode.clone()),
            before_keys,
            overwrite: false,
            started_ms: self.clock_ms,
            command: UiCommand::Act {
                action: action.into(),
                params: value.clone(),
            },
        };
        let mut details = vec![
            format!("{}: {key}", kind.key_param()),
            format!("Tracking mode on recall: {mode}"),
        ];
        if let Some(summary) = picture_summary(&value) {
            details.push(format!("Picture settings on recall: {summary}"));
        }
        details.push("Recall settings are stored by the camera and cannot be read back.".into());
        self.show_card_confirm(
            "Preset recall settings".into(),
            format!(
                "Save the recall settings for {} \"{}\"?",
                kind.singular().to_lowercase(),
                card.display_name()
            ),
            details,
            "Save settings",
            false,
            pending,
        )
    }

    fn show_card_confirm(
        &mut self,
        title: String,
        message: String,
        details: Vec<String>,
        confirm_label: &str,
        danger: bool,
        plan: CardCommandPending,
    ) -> Vec<Effect> {
        let UiCommand::Act { action, params } = &plan.command else {
            return self.fail_local("card action must be a command".into());
        };
        let action = action.clone();
        let params = params.clone();
        self.pending_card_plan = Some(plan);
        self.focus_restore = self.focus;
        self.focus = Some(Hit::ModalConfirm);
        self.focus_visible = true;
        self.modal = Some(ModalState::Confirm {
            title,
            message,
            details,
            confirm_label: confirm_label.into(),
            danger,
            action,
            params,
            undo: None,
            camera_check: false,
        });
        vec![Effect::Redraw]
    }

    pub fn confirm_card_plan(&mut self, action: &str, params: &Value) -> Option<Vec<Effect>> {
        let mut plan = self.pending_card_plan.take()?;
        let matches = matches!(
            &plan.command,
            UiCommand::Act { action: pending_action, params: pending_params }
                if pending_action == action && pending_params == params
        );
        if !matches {
            self.pending_card_plan = Some(plan);
            return None;
        }
        plan.started_ms = self.clock_ms;
        self.action_drafts.remove(&plan.action);
        let command = plan.command.clone();
        self.card_command_pending = Some(plan);
        Some(self.command_effect(command))
    }

    pub fn cancel_card_flows(&mut self) {
        if let Some(plan) = self.pending_card_plan.take() {
            self.action_drafts.remove(&plan.action);
        }
        if let Some(flow) = self.pending_card_editor.take() {
            let action = match flow {
                CardEditorFlow::Save(kind) => Some(kind.save_action()),
                CardEditorFlow::Rename { kind, .. } => Some(kind.rename_action()),
                CardEditorFlow::SetMode { kind, .. } => kind.set_mode_action(),
            };
            if let Some(action) = action {
                self.action_drafts.remove(action);
            }
        }
    }

    pub fn card_command_finished(
        &mut self,
        command: &UiCommand,
        result: Result<(), String>,
        now: u64,
    ) -> Vec<Effect> {
        let Some(pending) = self.card_command_pending.clone() else {
            return Vec::new();
        };
        if pending.command != *command {
            return Vec::new();
        }
        self.card_command_pending = None;
        let elapsed_ms = now.saturating_sub(pending.started_ms);
        let outcome = match result {
            Err(message) => CardOutcome {
                kind: pending.kind,
                key: pending.key_hint,
                action: pending.action.clone(),
                status: CardOutcomeStatus::Failed,
                detail: format!("{} failed: {message}", pending.action),
                elapsed_ms,
                target: pending.target_pose,
                actual: None,
            },
            Ok(()) => self.card_command_success(&pending, elapsed_ms),
        };
        self.store_card_outcome(outcome);
        vec![Effect::Redraw]
    }

    fn card_command_success(
        &mut self,
        pending: &CardCommandPending,
        elapsed_ms: u64,
    ) -> CardOutcome {
        let kind = pending.kind;
        let mut key = pending.key_hint;
        let mut target_pose = pending.target_pose;
        let mut target_mode = pending.target_mode.clone();
        let mut status = CardOutcomeStatus::Saved;
        let mut detail = format!("{} accepted", pending.action);
        if pending.action == kind.save_action() {
            if kind == CardKind::Preset {
                if let Some(slot) = key {
                    match find_card(self, kind, slot) {
                        Some(card) => {
                            let name_ok = pending.name.trim().is_empty()
                                || card.name.trim() == pending.name.trim();
                            let pose_ok = pending.target_pose.is_some_and(|target| {
                                card.pose.is_some_and(|pose| target.within(pose))
                            });
                            if name_ok && pose_ok {
                                status = CardOutcomeStatus::Saved;
                                detail = format!(
                                    "saved preset {} as \"{}\" · {}",
                                    slot + 1,
                                    card.display_name(),
                                    card.pose_text()
                                );
                                if let Some(mode) = &pending.target_mode {
                                    self.card_modes.insert(card_mode_key(slot), mode.clone());
                                }
                                let summary = match &pending.command {
                                    UiCommand::Act { params, .. } => picture_summary(params),
                                    _ => None,
                                };
                                if let Some(summary) = summary {
                                    self.card_pictures.insert(card_mode_key(slot), summary);
                                } else {
                                    self.card_pictures.remove(&card_mode_key(slot));
                                }
                            } else {
                                status = CardOutcomeStatus::Mismatch;
                                detail = format!(
                                    "save accepted but readback differs: stored \"{}\" {} (expected \"{}\" {})",
                                    card.display_name(),
                                    card.pose_text(),
                                    pending.name,
                                    pending
                                        .target_pose
                                        .map(CardPose::summary)
                                        .unwrap_or_else(|| "no pose".into())
                                );
                            }
                        }
                        None => {
                            status = CardOutcomeStatus::Mismatch;
                            detail = format!(
                                "save accepted but preset slot {} is absent from readback",
                                slot + 1
                            );
                        }
                    }
                }
            } else {
                let new_card = parse_cards(self, kind)
                    .cards
                    .into_iter()
                    .find(|card| !pending.before_keys.contains(&card.key))
                    .or_else(|| {
                        parse_cards(self, kind)
                            .cards
                            .into_iter()
                            .filter(|card| !pending.before_keys.contains(&card.key))
                            .find(|card| card.name.trim() == pending.name.trim())
                    });
                match new_card {
                    Some(card) => {
                        key = Some(card.key);
                        let pose_ok = pending.target_pose.is_some_and(|target| {
                            card.pose.is_some_and(|pose| target.within(pose))
                        });
                        if pose_ok {
                            status = CardOutcomeStatus::Saved;
                            detail = format!(
                                "saved view {} \"{}\" · {}",
                                card.key,
                                card.display_name(),
                                card.pose_text()
                            );
                        } else {
                            status = CardOutcomeStatus::Mismatch;
                            detail = format!(
                                "save accepted as view {} but readback differs: \"{}\" {} (expected {})",
                                card.key,
                                card.display_name(),
                                card.pose_text(),
                                pending
                                    .target_pose
                                    .map(CardPose::summary)
                                    .unwrap_or_else(|| "no pose".into())
                            );
                        }
                    }
                    None => {
                        status = CardOutcomeStatus::Mismatch;
                        detail = "save accepted but no new view appeared in readback".into();
                    }
                }
            }
        } else if pending.action == kind.rename_action() {
            status = CardOutcomeStatus::Mismatch;
            detail = "rename accepted but card is absent from readback".into();
            if let Some(existing) = key.and_then(|key| find_card(self, kind, key)) {
                if existing.name.trim() == pending.name.trim() {
                    status = CardOutcomeStatus::Renamed;
                    detail = format!(
                        "renamed {} {} to \"{}\"",
                        kind.singular().to_lowercase(),
                        existing.key + 1,
                        existing.display_name()
                    );
                } else {
                    detail = format!(
                        "rename accepted but readback still shows \"{}\" (expected \"{}\")",
                        existing.display_name(),
                        pending.name
                    );
                }
            }
        } else if pending.action == kind.delete_action() {
            let exists = key.is_some_and(|key| find_card(self, kind, key).is_some());
            if exists {
                status = CardOutcomeStatus::Mismatch;
                detail = format!(
                    "delete accepted but {} {} remains in readback",
                    kind.singular().to_lowercase(),
                    key.unwrap_or(0) + 1
                );
            } else {
                status = CardOutcomeStatus::Deleted;
                detail = format!(
                    "deleted {} {}",
                    kind.singular().to_lowercase(),
                    key.map(|key| key + 1).unwrap_or(0)
                );
                if let Some(key) = key {
                    self.card_modes.remove(&card_mode_key(key));
                    self.card_pictures.remove(&card_mode_key(key));
                    self.card_outcomes.remove(&outcome_key(kind, key));
                }
            }
        } else if kind.set_mode_action() == Some(pending.action.as_str()) {
            let mode = pending.target_mode.clone().unwrap_or_else(|| "keep".into());
            if let Some(key) = key {
                if mode == "keep" {
                    self.card_modes.remove(&card_mode_key(key));
                    detail = format!(
                        "preset {} will keep the current tracking mode on recall (cannot be read back)",
                        key + 1
                    );
                } else {
                    self.card_modes.insert(card_mode_key(key), mode.clone());
                    detail = format!(
                        "preset {} will apply tracking mode \"{mode}\" on recall (mode cannot be read back)",
                        key + 1
                    );
                }
                let summary = match &pending.command {
                    UiCommand::Act { params, .. } => picture_summary(params),
                    _ => None,
                };
                if let Some(summary) = summary {
                    self.card_pictures
                        .insert(card_mode_key(key), summary.clone());
                    detail.push_str(&format!(" · {summary}"));
                } else {
                    self.card_pictures.remove(&card_mode_key(key));
                }
                status = CardOutcomeStatus::ModeSet;
            }
            target_mode = Some(mode);
        }
        let _ = &mut target_pose;
        let _ = &mut target_mode;
        CardOutcome {
            kind,
            key,
            action: pending.action.clone(),
            status,
            detail,
            elapsed_ms,
            target: pending.target_pose,
            actual: None,
        }
    }

    pub fn store_card_outcome(&mut self, outcome: CardOutcome) {
        if let Some(key) = outcome.key {
            self.card_outcomes
                .insert(outcome_key(outcome.kind, key), outcome.clone());
        }
        self.last_event = outcome.detail.clone();
        self.record_event(format!(
            "card {}: {}",
            outcome.status.label().to_lowercase(),
            outcome.detail
        ));
        self.last_card_outcome = Some(outcome);
    }

    pub fn capture_card_thumbnail(&mut self, kind: CardKind, key: u32) -> Vec<Effect> {
        let Some(card) = find_card(self, kind, key) else {
            return self.fail_local("card is no longer available".into());
        };
        if let Some(reason) = self.card_thumbnail_gate() {
            return self.fail_local(reason);
        }
        let cache_key = card.cache_key(self);
        self.card_thumbnail_errors.remove(&cache_key);
        self.last_event = format!("capturing thumbnail for {}", card.display_name());
        vec![
            Effect::CaptureCardThumbnail {
                kind,
                key,
                cache_key,
            },
            Effect::Redraw,
        ]
    }

    pub fn apply_card_thumbnail(
        &mut self,
        cache_key: String,
        result: Result<String, String>,
    ) -> Vec<Effect> {
        match result {
            Ok(path) => {
                self.last_event = format!("thumbnail saved {path}");
                self.card_thumbnail_errors.remove(&cache_key);
                self.card_thumbnails.insert(cache_key, path);
                self.record_event("thumbnail saved");
            }
            Err(message) => {
                self.last_event = format!("thumbnail failed: {message}");
                self.card_thumbnail_errors
                    .insert(cache_key, message.clone());
                self.record_event(format!("error: thumbnail {message}"));
            }
        }
        vec![Effect::Redraw]
    }

    pub fn card_thumbnail(&self, card: &StoredCard) -> Option<&str> {
        self.card_thumbnails
            .get(&card.cache_key(self))
            .map(String::as_str)
    }

    pub fn card_thumbnail_error(&self, card: &StoredCard) -> Option<&str> {
        self.card_thumbnail_errors
            .get(&card.cache_key(self))
            .map(String::as_str)
    }

    pub fn clear_card_thumbnails(&mut self) -> Vec<Effect> {
        self.clear_card_thumbnail_state();
        self.last_event = "cleared cached thumbnails".into();
        self.record_event("cleared cached thumbnails");
        vec![Effect::ClearCardThumbnails, Effect::Redraw]
    }

    pub fn clear_card_thumbnail_state(&mut self) {
        self.card_thumbnails.clear();
        self.card_thumbnail_errors.clear();
    }

    pub fn reset_card_state_for_device_change(&mut self) {
        self.card_recall = None;
        self.card_command_pending = None;
        self.card_outcomes.clear();
        self.last_card_outcome = None;
        self.card_modes.clear();
        self.pending_card_editor = None;
        self.pending_card_plan = None;
        self.clear_card_thumbnail_state();
        self.pending_effects.push(Effect::ClearCardThumbnails);
    }

    pub fn card_outcome_for(&self, kind: CardKind, key: u32) -> Option<&CardOutcome> {
        self.card_outcomes.get(&outcome_key(kind, key))
    }

    pub fn card_recall_target(&self, kind: CardKind, card: &StoredCard) -> Option<String> {
        card_mode_target(self, kind, card)
    }

    pub fn prune_card_outcomes(&mut self) {
        for kind in [CardKind::Preset, CardKind::View] {
            let keys: std::collections::BTreeSet<u32> = parse_cards(self, kind)
                .cards
                .into_iter()
                .map(|card| card.key)
                .collect();
            let prefix = format!("{}:", kind.cache_prefix());
            self.card_outcomes.retain(|key, outcome| {
                !key.starts_with(&prefix)
                    || outcome.key.is_none()
                    || outcome.key.is_some_and(|key| keys.contains(&key))
            });
        }
    }
}
