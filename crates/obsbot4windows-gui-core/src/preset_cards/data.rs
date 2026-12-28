use crate::model::State;
use crate::panels::PanelKind;
use serde_json::{Value, json};
use std::fmt;

pub const CARD_RECALL_SETTLE_MS: u64 = 600;
pub const CARD_RECALL_TIMEOUT_MS: u64 = 12_000;
pub const CARD_COMMAND_TIMEOUT_MS: u64 = 8_000;
pub const POSE_PAN_TILT_TOLERANCE: f64 = 0.6;
pub const POSE_ZOOM_TOLERANCE: f64 = 0.05;
pub const CARD_THUMBNAIL_LIMIT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CardKind {
    Preset,
    View,
}

impl CardKind {
    pub fn panel_kind(self) -> PanelKind {
        match self {
            CardKind::Preset => PanelKind::Presets,
            CardKind::View => PanelKind::Views,
        }
    }

    pub fn list_path(self) -> &'static str {
        match self {
            CardKind::Preset => "presets",
            CardKind::View => "views",
        }
    }

    pub fn singular(self) -> &'static str {
        match self {
            CardKind::Preset => "Preset",
            CardKind::View => "View",
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            CardKind::Preset => "Presets",
            CardKind::View => "Views",
        }
    }

    pub fn key_param(self) -> &'static str {
        match self {
            CardKind::Preset => "slot",
            CardKind::View => "id",
        }
    }

    pub fn save_action(self) -> &'static str {
        match self {
            CardKind::Preset => "preset.save",
            CardKind::View => "view.save",
        }
    }

    pub fn recall_action(self) -> &'static str {
        match self {
            CardKind::Preset => "preset.recall",
            CardKind::View => "view.go",
        }
    }

    pub fn rename_action(self) -> &'static str {
        match self {
            CardKind::Preset => "preset.rename",
            CardKind::View => "view.rename",
        }
    }

    pub fn delete_action(self) -> &'static str {
        match self {
            CardKind::Preset => "preset.delete",
            CardKind::View => "view.delete",
        }
    }

    pub fn set_mode_action(self) -> Option<&'static str> {
        match self {
            CardKind::Preset => Some("preset.set_mode"),
            CardKind::View => None,
        }
    }

    pub fn default_name(self, key: u32) -> String {
        match self {
            CardKind::Preset => format!("Preset {}", key + 1),
            CardKind::View => format!("View {key}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardPose {
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
}

impl CardPose {
    pub fn from_value(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        Some(Self {
            pan: object.get("pan")?.as_f64()?,
            tilt: object.get("tilt")?.as_f64()?,
            zoom: object.get("zoom")?.as_f64()?,
        })
    }

    pub fn from_state(state: &State) -> Option<Self> {
        let pan = f64::from(state.pan?);
        let tilt = f64::from(state.tilt?);
        let zoom = state
            .field("zoom.factor")
            .and_then(|field| field.number())
            .or_else(|| {
                state
                    .raw_state
                    .as_ref()
                    .and_then(|raw| raw.at("zoom.factor"))
                    .and_then(Value::as_f64)
            })
            .unwrap_or(1.0);
        Some(Self { pan, tilt, zoom })
    }

    pub fn to_value(self) -> Value {
        json!({
            "pan": round(self.pan, 0.1),
            "tilt": round(self.tilt, 0.1),
            "zoom": round(self.zoom, 0.01),
        })
    }

    pub fn summary(self) -> String {
        format!(
            "pan {:.1}° · tilt {:.1}° · zoom {:.2}×",
            self.pan, self.tilt, self.zoom
        )
    }

    pub fn delta(self, actual: CardPose) -> CardPoseDelta {
        CardPoseDelta {
            pan: actual.pan - self.pan,
            tilt: actual.tilt - self.tilt,
            zoom: actual.zoom - self.zoom,
        }
    }

    pub fn within(self, actual: CardPose) -> bool {
        (self.pan - actual.pan).abs() <= POSE_PAN_TILT_TOLERANCE
            && (self.tilt - actual.tilt).abs() <= POSE_PAN_TILT_TOLERANCE
            && (self.zoom - actual.zoom).abs() <= POSE_ZOOM_TOLERANCE
    }
}

fn round(value: f64, precision: f64) -> f64 {
    (value / precision).round() * precision
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardPoseDelta {
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
}

impl CardPoseDelta {
    pub fn summary(self) -> String {
        format!(
            "Δpan {:+.1}° · Δtilt {:+.1}° · Δzoom {:+.2}×",
            self.pan, self.tilt, self.zoom
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoredCard {
    pub kind: CardKind,
    pub key: u32,
    pub name: String,
    pub pose: Option<CardPose>,
    pub mode: Option<String>,
}

impl StoredCard {
    pub fn display_name(&self) -> String {
        if self.name.trim().is_empty() {
            self.kind.default_name(self.key)
        } else {
            self.name.clone()
        }
    }

    pub fn pose_text(&self) -> String {
        self.pose
            .map(CardPose::summary)
            .unwrap_or_else(|| "pose not reported".into())
    }

    pub fn cache_key(&self, state: &State) -> String {
        let identity = card_identity(state);
        let pose = self
            .pose
            .map(|pose| format!("{:.1},{:.1},{:.2}", pose.pan, pose.tilt, pose.zoom))
            .unwrap_or_else(|| "nopose".into());
        let raw = format!(
            "{}|{}|{}|{}|{}|{}",
            identity,
            self.kind.cache_prefix(),
            self.key,
            self.name,
            pose,
            self.mode.as_deref().unwrap_or("")
        );
        let hash = fnv1a64(&raw);
        format!(
            "{}-{}-{}-{:016x}",
            sanitize_component(&identity, 40),
            self.kind.cache_prefix(),
            self.key,
            hash
        )
    }
}

impl CardKind {
    pub fn cache_prefix(self) -> &'static str {
        match self {
            CardKind::Preset => "preset",
            CardKind::View => "view",
        }
    }
}

impl fmt::Display for CardKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.singular())
    }
}

pub fn card_identity(state: &State) -> String {
    if let Some(device) = &state.device {
        let serial = device
            .serial
            .clone()
            .filter(|serial| !serial.trim().is_empty())
            .unwrap_or_else(|| device.id.clone());
        format!("{}-{}", device.model, serial)
    } else {
        "unknown".into()
    }
}

pub fn sanitize_component(value: &str, max_len: usize) -> String {
    let cleaned: String = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "camera".into()
    } else {
        cleaned.chars().take(max_len).collect()
    }
}

fn fnv1a64(value: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in value.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardList {
    pub cards: Vec<StoredCard>,
    pub limit: Option<u32>,
    pub unread: bool,
}

pub fn parse_cards(state: &State, kind: CardKind) -> CardList {
    let path = kind.list_path();
    let unread = state.unread.contains(path);
    let raw = state.raw_state.as_ref().and_then(|raw| raw.at(path));
    let mut cards = Vec::new();
    if let Some(Value::Array(items)) = raw {
        let key_field = kind.key_param();
        for (index, item) in items.iter().enumerate() {
            let Some(object) = item.as_object() else {
                continue;
            };
            let key = object
                .get(key_field)
                .and_then(Value::as_u64)
                .map(|value| value as u32)
                .or_else(|| {
                    object
                        .get(key_field)
                        .and_then(Value::as_f64)
                        .map(|value| value.max(0.0) as u32)
                })
                .unwrap_or(index as u32);
            let name = object
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let pose = object.get("pose").and_then(CardPose::from_value);
            let mode = object
                .get("mode")
                .and_then(Value::as_str)
                .map(str::to_string);
            cards.push(StoredCard {
                kind,
                key,
                name,
                pose,
                mode,
            });
        }
    }
    cards.sort_by_key(|card| card.key);
    let limit = state
        .description
        .as_ref()
        .and_then(|description| description.limits.get(path))
        .copied();
    CardList {
        cards,
        limit,
        unread,
    }
}

pub fn find_card(state: &State, kind: CardKind, key: u32) -> Option<StoredCard> {
    parse_cards(state, kind)
        .cards
        .into_iter()
        .find(|card| card.key == key)
}

pub fn next_free_slot(state: &State) -> Option<u32> {
    let list = parse_cards(state, CardKind::Preset);
    let limit = list.limit.unwrap_or(3);
    (0..limit).find(|slot| !list.cards.iter().any(|card| card.key == *slot))
}
