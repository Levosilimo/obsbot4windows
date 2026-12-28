use crate::model::{Effect, UiCommand};
use crate::preset_cards::actions::{card_mode_target, outcome_key};
use crate::preset_cards::data::{
    CARD_COMMAND_TIMEOUT_MS, CARD_RECALL_SETTLE_MS, CARD_RECALL_TIMEOUT_MS, CardKind, CardPose,
    find_card,
};
use crate::preset_cards::types::{CardOutcome, CardOutcomeStatus, CardRecallRun};
use obsbot_proto::values::number;
use std::collections::BTreeMap;

impl crate::model::State {
    pub fn start_card_recall(&mut self, kind: CardKind, key: u32) -> Vec<Effect> {
        let action = kind.recall_action();
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        if self.card_recall.is_some() {
            return self.fail_local("a recall is already running".into());
        }
        let Some(card) = find_card(self, kind, key) else {
            return self.fail_local("card is no longer available".into());
        };
        let Some(view) = self.action(action).cloned() else {
            return self.fail_local(format!("{action} is not supported by this camera"));
        };
        let mut drafts = BTreeMap::new();
        drafts.insert(kind.key_param().into(), number(f64::from(key)));
        let params = match crate::editor::build_action_params(action, &drafts, &view.params) {
            Ok(params) => params,
            Err(message) => return self.fail_local(message),
        };
        let command = UiCommand::Act {
            action: action.into(),
            params,
        };
        let target_mode = card_mode_target(self, kind, &card);
        self.card_outcomes.remove(&outcome_key(kind, key));
        self.error = None;
        self.last_card_outcome = None;
        self.last_event = format!(
            "recalling {} \"{}\"",
            kind.singular().to_lowercase(),
            card.display_name()
        );
        self.record_event(format!("send {}", command.label()));
        self.card_recall = Some(CardRecallRun {
            kind,
            key,
            name: card.display_name(),
            target_pose: card.pose,
            target_mode,
            command: command.clone(),
            started_ms: self.clock_ms,
            accepted_ms: None,
        });
        vec![Effect::Command(command), Effect::Redraw]
    }

    pub fn card_recall_active(&self) -> bool {
        self.card_recall.is_some()
    }

    pub fn card_recall_key(&self) -> Option<(CardKind, u32)> {
        self.card_recall.as_ref().map(|run| (run.kind, run.key))
    }

    pub fn card_recall_name(&self) -> Option<String> {
        self.card_recall.as_ref().map(|run| run.name.clone())
    }

    pub fn card_recall_command_finished(
        &mut self,
        command: &UiCommand,
        result: Result<(), String>,
        now: u64,
    ) -> bool {
        let Some(run) = self.card_recall.clone() else {
            return false;
        };
        if run.command != *command {
            return false;
        }
        match result {
            Ok(()) => {
                if let Some(active) = self.card_recall.as_mut() {
                    active.accepted_ms = Some(now);
                }
                self.last_event = format!(
                    "recall {} accepted; waiting for pose readback to settle",
                    run.name
                );
                self.record_event(format!("recall {} accepted", run.name));
                true
            }
            Err(message) => {
                self.finish_card_recall(
                    CardOutcomeStatus::Failed,
                    format!("recall failed: {message}"),
                    now,
                    CardPose::from_state(self),
                );
                true
            }
        }
    }

    pub fn card_recall_tick(&mut self, now: u64) -> Vec<Effect> {
        let Some(run) = self.card_recall.clone() else {
            return Vec::new();
        };
        let Some(accepted_ms) = run.accepted_ms else {
            if now.saturating_sub(run.started_ms) > CARD_COMMAND_TIMEOUT_MS {
                self.finish_card_recall(
                    CardOutcomeStatus::Failed,
                    format!("recall command did not finish within {CARD_COMMAND_TIMEOUT_MS} ms"),
                    now,
                    CardPose::from_state(self),
                );
                return vec![Effect::Redraw];
            }
            return Vec::new();
        };
        let elapsed = now.saturating_sub(accepted_ms);
        if elapsed < CARD_RECALL_SETTLE_MS {
            return Vec::new();
        }
        let live = CardPose::from_state(self);
        let Some(target) = run.target_pose else {
            self.finish_card_recall(
                CardOutcomeStatus::Mismatch,
                format!(
                    "recall {} · stored pose is not reported in card readback",
                    run.name
                ),
                now,
                live,
            );
            return vec![Effect::Redraw];
        };
        let mode_matches = match (&run.target_mode, &self.tracking) {
            (Some(target_mode), Some(actual)) => target_mode == actual,
            (Some(_), None) => false,
            (None, _) => true,
        };
        let pose_matches = live.is_some_and(|live| target.within(live));
        if pose_matches && mode_matches {
            self.finish_card_recall(
                CardOutcomeStatus::Reached,
                format!(
                    "recall {} reached in {elapsed} ms · live {} · target {}{}",
                    run.name,
                    live.map(CardPose::summary).unwrap_or_else(|| "none".into()),
                    target.summary(),
                    mode_note(&run.target_mode, &self.tracking)
                ),
                now,
                live,
            );
            return vec![Effect::Redraw];
        }
        let timed_out = elapsed >= CARD_RECALL_TIMEOUT_MS;
        let settle_grace = elapsed >= CARD_RECALL_SETTLE_MS * 2
            && pose_matches
            && !mode_matches
            && self.tracking.is_some();
        if timed_out || settle_grace {
            let reason = if timed_out {
                format!("settle timeout {CARD_RECALL_TIMEOUT_MS} ms")
            } else {
                "pose settled but mode differs".into()
            };
            let detail = match live {
                Some(actual) => format!(
                    "recall {} mismatch at {elapsed} ms ({reason}) · target {} · actual {} · {}{}",
                    run.name,
                    target.summary(),
                    actual.summary(),
                    target.delta(actual).summary(),
                    mode_note(&run.target_mode, &self.tracking)
                ),
                None => format!(
                    "recall {} mismatch at {elapsed} ms ({reason}) · target {} · live pose not reported{}",
                    run.name,
                    target.summary(),
                    mode_note(&run.target_mode, &self.tracking)
                ),
            };
            self.finish_card_recall(CardOutcomeStatus::Mismatch, detail, now, live);
            return vec![Effect::Redraw];
        }
        Vec::new()
    }

    fn finish_card_recall(
        &mut self,
        status: CardOutcomeStatus,
        detail: String,
        now: u64,
        actual: Option<CardPose>,
    ) {
        let Some(run) = self.card_recall.take() else {
            return;
        };
        let elapsed_ms = now.saturating_sub(run.started_ms);
        let outcome = CardOutcome {
            kind: run.kind,
            key: Some(run.key),
            action: run.command.label(),
            status,
            detail,
            elapsed_ms,
            target: run.target_pose,
            actual,
        };
        self.store_card_outcome(outcome);
    }
}

fn mode_note(target: &Option<String>, actual: &Option<String>) -> String {
    match target {
        Some(target) => format!(
            " · mode target {target} actual {}",
            actual.as_deref().unwrap_or("not reported")
        ),
        None => match actual {
            Some(actual) => format!(" · live mode {actual} (stored mode not reported)"),
            None => " · tracking mode not reported".into(),
        },
    }
}
