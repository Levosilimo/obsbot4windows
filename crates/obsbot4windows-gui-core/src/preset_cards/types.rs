use crate::model::UiCommand;
use crate::preset_cards::data::{CardKind, CardPose};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardOutcomeStatus {
    Recalling,
    Reached,
    Mismatch,
    Saved,
    Renamed,
    Deleted,
    ModeSet,
    Failed,
}

impl CardOutcomeStatus {
    pub fn label(self) -> &'static str {
        match self {
            CardOutcomeStatus::Recalling => "Recalling",
            CardOutcomeStatus::Reached => "Reached",
            CardOutcomeStatus::Mismatch => "Mismatch",
            CardOutcomeStatus::Saved => "Saved",
            CardOutcomeStatus::Renamed => "Renamed",
            CardOutcomeStatus::Deleted => "Deleted",
            CardOutcomeStatus::ModeSet => "Mode set",
            CardOutcomeStatus::Failed => "Failed",
        }
    }

    pub fn is_failure(self) -> bool {
        matches!(
            self,
            CardOutcomeStatus::Mismatch | CardOutcomeStatus::Failed
        )
    }

    pub fn is_success(self) -> bool {
        matches!(
            self,
            CardOutcomeStatus::Reached
                | CardOutcomeStatus::Saved
                | CardOutcomeStatus::Renamed
                | CardOutcomeStatus::Deleted
                | CardOutcomeStatus::ModeSet
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardOutcome {
    pub kind: CardKind,
    pub key: Option<u32>,
    pub action: String,
    pub status: CardOutcomeStatus,
    pub detail: String,
    pub elapsed_ms: u64,
    pub target: Option<CardPose>,
    pub actual: Option<CardPose>,
}

impl CardOutcome {
    pub fn title(&self) -> String {
        match self.key {
            Some(key) => format!("{} {}", self.kind.singular(), key + 1),
            None => self.kind.singular().to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardRecallRun {
    pub kind: CardKind,
    pub key: u32,
    pub name: String,
    pub target_pose: Option<CardPose>,
    pub target_mode: Option<String>,
    pub command: UiCommand,
    pub started_ms: u64,
    pub accepted_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardCommandPending {
    pub kind: CardKind,
    pub action: String,
    pub key_hint: Option<u32>,
    pub name: String,
    pub target_pose: Option<CardPose>,
    pub target_mode: Option<String>,
    pub before_keys: BTreeSet<u32>,
    pub overwrite: bool,
    pub started_ms: u64,
    pub command: UiCommand,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CardEditorFlow {
    Save(CardKind),
    Rename { kind: CardKind, key: u32 },
    SetMode { kind: CardKind, key: u32 },
}
