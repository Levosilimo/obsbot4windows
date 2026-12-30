use crate::binding::{ActionView, AsleepKind, FieldView, GimbalRange, format_json_value};
use crate::camera_check::{CameraCheckReport, CameraCheckRun};
use crate::editor::ModalState;
use crate::overlay::{OverlayHandle, OverlayState, OverlayTarget};
use crate::panels::PanelData;
use crate::preset_cards::{
    CardCommandPending, CardEditorFlow, CardKind, CardOutcome, CardRecallRun,
};
use crate::preview::{PreviewData, PreviewSnapshotData, PreviewState};
use crate::shell::DiagnosticsData;
use crate::updater::{UpdateData, UpdateManifest};
use obsbot_proto::values::{number, rounded};
use obsbot_proto::{Description, Device, State as ProtoState};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod actions;
mod focus;
mod interaction;
mod types;
mod updates;

pub use types::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connecting,
    Connected,
    Disconnected(String),
}

pub struct State {
    pub dark: bool,
    pub high_contrast: bool,
    pub focus: Option<Hit>,
    pub focus_visible: bool,
    pub focus_restore: Option<Hit>,
    pub a11y_hits: Vec<(Hit, RectF, bool)>,
    pub editor_focus_rect: Option<RectF>,
    pub editor_focus_index: Option<usize>,
    pub scale: f32,
    pub client_w: f32,
    pub client_h: f32,
    pub hover: Option<Hit>,
    pub pointer: (f32, f32),
    pub hover_since: Option<u64>,
    pub tooltip: Option<TooltipView>,
    pub context_menu: Option<ContextMenuState>,
    pub drag: Option<Drag>,
    pub jog_mode: bool,
    pub connection: ConnectionState,
    pub error: Option<String>,
    pub tray_error: Option<String>,
    pub last_event: String,
    pub events: Vec<ActivityEvent>,
    pub last_command: Option<CommandSummary>,
    pub command_in_flight: Option<String>,
    pub restart_wait: Option<RestartWait>,
    pub support_bundle: Option<SupportBundleOutcome>,
    pub diagnostics: DiagnosticsData,
    pub camera_check: Option<CameraCheckRun>,
    pub camera_check_report: Option<CameraCheckReport>,
    pub camera_check_counter: u64,
    pub card_recall: Option<CardRecallRun>,
    pub card_command_pending: Option<CardCommandPending>,
    pub card_outcomes: BTreeMap<String, CardOutcome>,
    pub last_card_outcome: Option<CardOutcome>,
    pub pending_card_editor: Option<CardEditorFlow>,
    pub pending_card_plan: Option<CardCommandPending>,
    pub card_thumbnails: BTreeMap<String, String>,
    pub card_thumbnail_errors: BTreeMap<String, String>,
    pub card_modes: BTreeMap<String, String>,
    pub card_pictures: BTreeMap<String, String>,
    pub clock_ms: u64,
    pub devices: Vec<Device>,
    pub daemon_version: Option<String>,
    pub device_id: Option<String>,
    pub device: Option<Device>,
    pub description: Option<Description>,
    pub raw_state: Option<ProtoState>,
    pub rev: Option<u64>,
    pub available: bool,
    pub asleep: bool,
    pub on_air: bool,
    pub on_air_apps: Vec<String>,
    pub fields: BTreeMap<String, FieldView>,
    pub actions: BTreeMap<String, ActionView>,
    pub pending: BTreeSet<String>,
    pub unread: BTreeSet<String>,
    pub pan: Option<f32>,
    pub tilt: Option<f32>,
    pub tracking: Option<String>,
    pub tracking_modes: Vec<String>,
    pub brightness_draft: Option<f64>,
    pub exposure_draft: Option<f64>,
    pub gimbal_target: Option<(f32, f32)>,
    pub gimbal_turn_speeds: Option<(f32, f32)>,
    pub last_turn_speeds: Option<(f32, f32)>,
    pub hits: Vec<(Hit, RectF)>,
    pub brightness_slider: RectF,
    pub gimbal_pad: RectF,
    pub preview: PreviewData,
    pub preview_stop_plan: Option<PreviewStopPlan>,
    pub preview_dock_collapsed: bool,
    pub pause_preview_inactive: bool,
    pub compact_mode: bool,
    pub overlay: OverlayState,
    pub update: UpdateData,
    pub panels: Vec<PanelData>,
    pub panel_index: usize,
    pub panel_setting_paths: Vec<String>,
    pub panel_action_names: Vec<String>,
    pub scroll: f32,
    pub scroll_max: f32,
    pub scroll_rect: RectF,
    pub sidebar_scroll: f32,
    pub sidebar_scroll_max: f32,
    pub sidebar_scroll_rect: RectF,
    pub collapsed_nav_groups: BTreeSet<String>,
    pub field_drafts: BTreeMap<String, Value>,
    pub action_drafts: BTreeMap<String, BTreeMap<String, Value>>,
    pub modal: Option<ModalState>,
    pub settings_query: String,
    pub settings_scope_all: bool,
    pub settings_modified_only: bool,
    pub settings_search_focus: bool,
    pub settings_search_rect: RectF,
    pub collapsed_sections: BTreeSet<String>,
    pub settings_undo: Option<UndoChange>,
    pub pending_undo: Option<PendingUndo>,
    pub undo_in_flight: bool,
    pub focus_path: Option<String>,
    pub pending_effects: Vec<Effect>,
}

impl State {
    pub fn new(light: bool) -> Self {
        Self {
            dark: !light,
            high_contrast: false,
            focus: None,
            focus_visible: false,
            focus_restore: None,
            a11y_hits: Vec::new(),
            editor_focus_rect: None,
            editor_focus_index: None,
            scale: 1.0,
            client_w: 1180.0,
            client_h: 820.0,
            hover: None,
            pointer: (0.0, 0.0),
            hover_since: None,
            tooltip: None,
            context_menu: None,
            drag: None,
            jog_mode: false,
            connection: ConnectionState::Connecting,
            error: None,
            tray_error: None,
            last_event: "connecting to daemon".into(),
            events: Vec::new(),
            last_command: None,
            command_in_flight: None,
            restart_wait: None,
            support_bundle: None,
            diagnostics: DiagnosticsData::default(),
            camera_check: None,
            camera_check_report: None,
            camera_check_counter: 0,
            card_recall: None,
            card_command_pending: None,
            card_outcomes: BTreeMap::new(),
            last_card_outcome: None,
            pending_card_editor: None,
            pending_card_plan: None,
            card_thumbnails: BTreeMap::new(),
            card_thumbnail_errors: BTreeMap::new(),
            card_modes: BTreeMap::new(),
            card_pictures: BTreeMap::new(),
            clock_ms: 0,
            devices: Vec::new(),
            daemon_version: None,
            device_id: None,
            device: None,
            description: None,
            raw_state: None,
            rev: None,
            available: false,
            asleep: false,
            on_air: false,
            on_air_apps: Vec::new(),
            fields: BTreeMap::new(),
            actions: BTreeMap::new(),
            pending: BTreeSet::new(),
            unread: BTreeSet::new(),
            pan: None,
            tilt: None,
            tracking: None,
            tracking_modes: Vec::new(),
            brightness_draft: None,
            exposure_draft: None,
            gimbal_target: None,
            gimbal_turn_speeds: None,
            last_turn_speeds: None,
            hits: Vec::new(),
            brightness_slider: RectF::default(),
            gimbal_pad: RectF::default(),
            preview: PreviewData::default(),
            preview_stop_plan: None,
            preview_dock_collapsed: false,
            pause_preview_inactive: true,
            compact_mode: false,
            overlay: OverlayState::default(),
            update: UpdateData::default(),
            panels: crate::panels::panel_defs(None),
            panel_index: 0,
            panel_setting_paths: Vec::new(),
            panel_action_names: Vec::new(),
            scroll: 0.0,
            scroll_max: 0.0,
            scroll_rect: RectF::default(),
            sidebar_scroll: 0.0,
            sidebar_scroll_max: 0.0,
            sidebar_scroll_rect: RectF::default(),
            collapsed_nav_groups: BTreeSet::new(),
            field_drafts: BTreeMap::new(),
            action_drafts: BTreeMap::new(),
            modal: None,
            settings_query: String::new(),
            settings_scope_all: false,
            settings_modified_only: false,
            settings_search_focus: false,
            settings_search_rect: RectF::default(),
            collapsed_sections: crate::filter::default_collapsed_sections(),
            settings_undo: None,
            pending_undo: None,
            undo_in_flight: false,
            focus_path: None,
            pending_effects: Vec::new(),
        }
    }

    pub fn on_size(&mut self, width: u32, height: u32, dpi: u32) {
        self.scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        self.client_w = width as f32 / self.scale;
        self.client_h = height as f32 / self.scale;
    }

    pub fn connection_label(&self) -> &str {
        match &self.connection {
            ConnectionState::Connecting => "Connecting",
            ConnectionState::Connected if self.device_id.is_none() => "No camera",
            ConnectionState::Connected if !self.available => "Unavailable",
            ConnectionState::Connected => "Connected",
            ConnectionState::Disconnected(_) => "Disconnected",
        }
    }

    pub fn disconnect_detail(&self) -> Option<&str> {
        match &self.connection {
            ConnectionState::Disconnected(message) => Some(message.as_str()),
            _ => None,
        }
    }

    pub fn error_text(&self) -> Option<String> {
        self.error
            .as_deref()
            .map(crate::errors::friendly_camera_error)
    }

    pub fn tray_error_text(&self) -> Option<String> {
        self.tray_error
            .as_deref()
            .map(crate::errors::friendly_camera_error)
    }

    pub fn device_model(&self) -> Option<&str> {
        self.device.as_ref().map(|d| d.model.as_str())
    }

    pub fn device_name(&self) -> Option<&str> {
        self.device.as_ref().map(|d| d.name.as_str())
    }

    pub fn firmware(&self) -> Option<&str> {
        self.device.as_ref().and_then(|d| d.firmware.as_deref())
    }

    pub fn usb_id(&self) -> Option<String> {
        self.device
            .as_ref()
            .map(|d| format!("{}:{}", d.usb.vendor, d.usb.product))
    }

    pub fn field(&self, path: &str) -> Option<&FieldView> {
        self.fields.get(path)
    }

    pub fn action(&self, name: &str) -> Option<&ActionView> {
        self.actions.get(name)
    }

    pub fn field_disable_reason(&self, path: &str) -> Option<String> {
        let field = self.fields.get(path)?;
        if let Some(reason) = self.base_disable_reason() {
            return Some(reason);
        }
        if field.readonly {
            return Some("read-only".into());
        }
        if !field.writable {
            return Some("not writable".into());
        }
        if self.asleep && field.asleep_behavior == AsleepKind::Ignored {
            return Some("ignored while camera is asleep".into());
        }
        if let Some(req) = field.requires.iter().find(|r| !r.met) {
            return Some(req.text.clone());
        }
        None
    }

    pub fn action_disable_reason(&self, name: &str) -> Option<String> {
        let action = self.actions.get(name)?;
        if let Some(reason) = self.base_disable_reason() {
            return Some(reason);
        }
        if self.asleep && action.asleep == AsleepKind::Ignored {
            return Some("ignored while camera is asleep".into());
        }
        if let Some(req) = action.requires.iter().find(|r| !r.met) {
            return Some(req.text.clone());
        }
        None
    }

    pub(crate) fn base_disable_reason(&self) -> Option<String> {
        if self.connection != ConnectionState::Connected {
            return Some("daemon not connected".into());
        }
        if self.device_id.is_none() {
            return Some("no camera selected".into());
        }
        if !self.available {
            return Some("camera unavailable".into());
        }
        None
    }

    pub fn hit_disabled_reason(&self, hit: Hit) -> Option<String> {
        match hit {
            Hit::BrightnessSlider => self.field_disable_reason("image.brightness"),
            Hit::GimbalPad => {
                let action = if self.jog_mode {
                    "gimbal.turn"
                } else {
                    "gimbal.move"
                };
                self.action_disable_reason(action)
            }
            Hit::Theme
            | Hit::Refresh
            | Hit::OpenPreview
            | Hit::OpenGimbal
            | Hit::JogToggle
            | Hit::PreviewDockToggle
            | Hit::PreviewPauseInactiveToggle
            | Hit::CompactToggle => None,
            Hit::Sleep => {
                let action = if self.asleep { "wake" } else { "sleep" };
                self.action_disable_reason(action).or_else(|| {
                    self.action(action)
                        .is_none()
                        .then(|| format!("{action} is not supported by this camera"))
                })
            }
            Hit::StopTracking | Hit::TrackingMode(_) => self.field_disable_reason("tracking.mode"),
            Hit::Center => self.action_disable_reason("gimbal.move"),
            Hit::GimbalStop => self.action_disable_reason("gimbal.stop"),
            Hit::ApplyBrightness => self.field_disable_reason("image.brightness").or_else(|| {
                if self.brightness_dirty() {
                    self.pending_matches_draft("image.brightness", self.brightness_draft)
                } else {
                    self.pending_reason("image.brightness")
                        .or(Some("no changes to apply".into()))
                }
            }),
            Hit::FrameRate(_) => self.field_disable_reason("image.frame_rate"),
            Hit::AutoZoom => self.field_disable_reason("framing.auto_zoom"),
            Hit::ExposureMinus | Hit::ExposurePlus => self.field_disable_reason("exposure.time"),
            Hit::PreviewStart => self.preview_start_gate(),
            Hit::PreviewStop => self.preview_stop_gate(),
            Hit::PreviewSnapshot => self.preview.snapshot_gate().map(str::to_string),
            Hit::PreviewFormatMenu | Hit::PreviewFormatPreset(_) => {
                if self.camera_check_active() {
                    Some("camera check in progress".into())
                } else if self.preview.formats.is_empty() {
                    Some("preview formats unavailable".into())
                } else {
                    None
                }
            }
            Hit::ApplyExposure => self.field_disable_reason("exposure.time").or_else(|| {
                if self.exposure_dirty() {
                    self.pending_matches_draft("exposure.time", self.exposure_draft)
                } else {
                    self.pending_reason("exposure.time")
                        .or(Some("no changes to apply".into()))
                }
            }),
            Hit::CardSaveCurrent(_)
            | Hit::CardRecall(_, _)
            | Hit::CardRename(_, _)
            | Hit::CardDelete(_, _)
            | Hit::CardSetMode(_, _)
            | Hit::CardThumbnail(_, _)
            | Hit::CardClearThumbnails
            | Hit::CardAdvancedToggle => self.card_hit_disable_reason(hit),
            Hit::OverlayToggle | Hit::OverlaySelect(_) => None,
            Hit::OverlayGrip(handle) => self.overlay_handle_disable_reason(handle),
            Hit::OverlayApply => self.overlay_apply_disable_reason(),
            Hit::OverlayReset | Hit::OverlayCancel => self.overlay_reset_disable_reason(),
            Hit::UpdateCheck => self.update_check_disable_reason(),
            Hit::UpdateInstall => self.update_install_disable_reason(),
            Hit::ExportSupportBundle => None,
            Hit::CopySupportBundlePath => self
                .support_bundle
                .is_none()
                .then(|| "no support bundle exported yet".into()),
            Hit::Nav(_)
            | Hit::NavGroupToggle(_)
            | Hit::ModalConfirm
            | Hit::ModalCancel
            | Hit::ModalField(_)
            | Hit::DiagnosticsAutostart
            | Hit::DiagnosticsCopyReport
            | Hit::DiagnosticsCopyLog
            | Hit::DiagnosticsOpenLink(_) => None,
            other => self.panel_hit_disable_reason(other),
        }
    }

    pub fn preview_start_gate(&self) -> Option<String> {
        if self.camera_check_active() {
            return Some("camera check in progress".into());
        }
        if !self.preview.available {
            return Some("preview is disabled by --no-preview".into());
        }
        if self.preview.is_active() {
            return Some("preview is already active".into());
        }
        if self.connection != ConnectionState::Connected {
            return Some("daemon not connected".into());
        }
        if self.device_id.is_none() {
            return Some("no camera selected".into());
        }
        if !self.available {
            return Some("camera unavailable".into());
        }
        if self.asleep || self.preview.state == PreviewState::Asleep {
            return Some("camera is asleep".into());
        }
        None
    }

    pub fn preview_stop_gate(&self) -> Option<String> {
        if self.camera_check_active() {
            return Some("camera check in progress".into());
        }
        if self.preview.is_active() || self.preview.state.is_blocked() {
            None
        } else {
            Some("preview is not active".into())
        }
    }

    pub fn apply_preview_snapshot(&mut self, result: Result<PreviewSnapshotData, String>) {
        match result {
            Ok(snapshot) => {
                self.last_event = format!("snapshot saved {}", snapshot.path);
                self.preview.snapshot = Some(snapshot);
                self.preview.snapshot_error = None;
            }
            Err(message) => {
                self.last_event = format!("snapshot failed: {message}");
                self.preview.snapshot_error = Some(message);
            }
        }
    }

    fn pending_matches_draft(&self, path: &str, draft: Option<f64>) -> Option<String> {
        let draft = draft?;
        self.field(path)
            .and_then(|field| field.pending.as_ref())
            .filter(|pending| pending.as_f64().is_some_and(|p| (p - draft).abs() < 1e-9))
            .map(|pending| format!("{path} pending {pending} (waiting for readback)"))
    }

    fn pending_reason(&self, path: &str) -> Option<String> {
        self.field(path)
            .and_then(|field| field.pending.as_ref())
            .map(|pending| format!("{path} pending {pending} (waiting for readback)"))
    }

    pub fn action_disabled(&self, name: &str) -> Option<String> {
        if self.connection != ConnectionState::Connected {
            return Some("daemon not connected".into());
        }
        if self.device_id.is_none() {
            return Some("no camera selected".into());
        }
        if !self.available {
            return Some("camera unavailable".into());
        }
        let action = self.actions.get(name)?;
        if self.asleep && action.asleep == AsleepKind::Ignored {
            return Some("ignored while camera is asleep".into());
        }
        if let Some(req) = action.requires.iter().find(|r| !r.met) {
            return Some(req.text.clone());
        }
        None
    }

    pub fn brightness_actual(&self) -> Option<f64> {
        self.field("image.brightness").and_then(FieldView::number)
    }

    pub fn brightness_value(&self) -> Option<f64> {
        self.brightness_draft.or_else(|| self.brightness_actual())
    }

    pub fn brightness_dirty(&self) -> bool {
        let Some(draft) = self.brightness_draft else {
            return false;
        };
        let Some(actual) = self.brightness_actual() else {
            return true;
        };
        if (actual - draft).abs() < 1e-9 {
            return false;
        }
        !self
            .field("image.brightness")
            .and_then(|field| field.pending.as_ref())
            .is_some_and(|pending| pending.as_f64().is_some_and(|p| (p - draft).abs() < 1e-9))
    }

    pub fn exposure_actual(&self) -> Option<f64> {
        self.field("exposure.time").and_then(FieldView::number)
    }

    pub fn exposure_value(&self) -> Option<f64> {
        self.exposure_draft.or_else(|| self.exposure_actual())
    }

    pub fn exposure_dirty(&self) -> bool {
        let Some(draft) = self.exposure_draft else {
            return false;
        };
        let Some(actual) = self.exposure_actual() else {
            return true;
        };
        if (actual - draft).abs() < 1e-9 {
            return false;
        }
        !self
            .field("exposure.time")
            .and_then(|field| field.pending.as_ref())
            .is_some_and(|pending| pending.as_f64().is_some_and(|p| (p - draft).abs() < 1e-9))
    }

    pub fn frame_rate_options(&self) -> Vec<u32> {
        let Some(field) = self.field("image.frame_rate") else {
            return Vec::new();
        };
        match (field.min, field.max) {
            (Some(min), Some(max)) if max > min => vec![min.round() as u32, max.round() as u32],
            (Some(value), _) => vec![value.round() as u32],
            _ => Vec::new(),
        }
    }

    pub fn tracking_label(&self) -> String {
        self.tracking.clone().unwrap_or_else(|| "—".into())
    }

    pub fn pose_text(&self) -> String {
        let pan = self
            .field("gimbal.pan")
            .map(|field| match self.pan {
                Some(value) => field.value_with_number(value as f64),
                None => field.value_text(),
            })
            .unwrap_or_else(|| "—".into());
        let tilt = self
            .field("gimbal.tilt")
            .map(|field| match self.tilt {
                Some(value) => field.value_with_number(value as f64),
                None => field.value_text(),
            })
            .unwrap_or_else(|| "—".into());
        format!("pan {pan}   tilt {tilt}")
    }

    pub fn target_text(&self) -> Option<String> {
        self.gimbal_target
            .map(|(pan, tilt)| format!("target pan {pan:+.1}° tilt {tilt:+.1}°"))
    }

    pub fn turn_text(&self) -> Option<String> {
        self.gimbal_turn_speeds
            .map(|(pan, tilt)| format!("jog pan {pan:+.1}°/s tilt {tilt:+.1}°/s"))
    }
}

pub fn abbreviate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn number_range(field: &FieldView) -> (f64, f64, f64) {
    (
        field.min.unwrap_or(0.0),
        field.max.unwrap_or(100.0),
        field.step.filter(|s| *s > 0.0).unwrap_or(1.0),
    )
}

fn snap(value: f64, min: f64, max: f64, step: f64) -> f64 {
    let stepped = ((value - min) / step).round() * step + min;
    let clamped = stepped.clamp(min, max);
    rounded(clamped, step).as_f64().unwrap_or(clamped)
}

fn round_tenth(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

impl FieldView {
    pub fn value_with_number(&self, value: f64) -> String {
        let rounded_value = self
            .precision
            .map(|p| rounded(value, p))
            .unwrap_or_else(|| number(value));
        match &self.unit {
            Some(unit) => format!("{rounded_value} {unit}"),
            None => rounded_value.to_string(),
        }
    }
}
fn activity_kind(message: &str) -> &'static str {
    if message.starts_with("error:") || message.starts_with("failed ") || message.contains("failed")
    {
        "error"
    } else if message.starts_with("send ") || message.starts_with("ok ") {
        "command"
    } else if message.starts_with("connected")
        || message.starts_with("disconnected")
        || message.starts_with("state rev")
        || message.starts_with("device")
    {
        "connection"
    } else if message.starts_with("camera check") {
        "check"
    } else {
        "event"
    }
}

#[cfg(test)]
mod tests {
    use super::{Drag, Effect, GimbalMapping, Hit, RectF, State, UiCommand};
    use crate::binding::GimbalRange;
    use crate::preview::{PreviewSnapshotData, PreviewState};
    use obsbot_proto::description::Description;
    use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState, Support, Usb};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn range() -> GimbalRange {
        GimbalRange {
            pan_min: -150.0,
            pan_max: 150.0,
            tilt_min: -70.0,
            tilt_max: 90.0,
            turn_pan: Some((-178.0, 178.0)),
            turn_tilt: Some((-178.0, 178.0)),
        }
    }

    fn state() -> State {
        let desc: Description = obsbot_device::models::tiny2lite::description::description();
        let device = Device {
            id: "sn:test".into(),
            name: "OBSBOT Tiny 2 Lite".into(),
            model: "tiny2lite".into(),
            support: Support::Tested,
            serial: None,
            firmware: Some("6.2.5.3".into()),
            video_node: None,
            available: true,
            replaced_by: None,
            leased_by: None,
            usb: Usb {
                vendor: "3564".into(),
                product: "fef9".into(),
                product_name: None,
                bcd_device: "0510".into(),
                path: "1-2".into(),
                serial_present: false,
                interfaces: Vec::new(),
                extension_units: Vec::new(),
            },
            description: desc,
        };
        let mut proto = ProtoState::new(true);
        proto.set("asleep", json!(false));
        proto.set("on_air.active", json!(false));
        proto.set("on_air.apps", json!([]));
        proto.set("gimbal.pan", json!(10.0));
        proto.set("gimbal.tilt", json!(20.0));
        proto.set("tracking.mode", json!("normal"));
        proto.set("image.brightness", json!(55));
        proto.set("image.frame_rate", json!(30));
        proto.set("framing.auto_zoom", json!(true));
        proto.set("exposure.mode", json!("manual"));
        proto.set("exposure.time", json!(7800));
        proto.set("zoom.field_of_view", json!("wide"));
        let mut states = BTreeMap::new();
        states.insert(
            device.id.clone(),
            RevState {
                rev: 13,
                state: proto,
            },
        );
        let mut s = State::new(false);
        s.apply_hello(&HelloOk {
            protocol: 2,
            daemon: "test".into(),
            devices: vec![device],
            states,
        });
        s
    }

    #[test]
    fn native_ui_rect_hit_edges_are_inclusive() {
        let rect = RectF::new(10.0, 20.0, 30.0, 40.0);
        assert!(rect.contains(10.0, 20.0));
        assert!(rect.contains(40.0, 60.0));
        assert!(!rect.contains(41.0, 60.0));
        assert!(!rect.contains(9.0, 20.0));
    }

    #[test]
    fn native_ui_gimbal_mapping_round_trips_and_clamps() {
        let pad = RectF::new(100.0, 50.0, 236.0, 236.0);
        let range = range();
        let (pan, tilt) =
            GimbalMapping::pan_tilt_at(pad, 100.0 + 236.0 * 0.5, 50.0 + 236.0 * 0.5, &range);
        assert!(pan.abs() < 0.001);
        assert!(tilt.abs() < 0.001);
        let (cx, cy) = GimbalMapping::marker_at(pad, pan, tilt, &range);
        assert!((cx - 218.0).abs() < 0.001);
        assert!((cy - 168.0).abs() < 0.001);
        let (right, top) = GimbalMapping::pan_tilt_at(pad, 1000.0, -1000.0, &range);
        assert_eq!((right, top), (150.0, 90.0));
        let (left, bottom) = GimbalMapping::pan_tilt_at(pad, -1000.0, 1000.0, &range);
        assert_eq!((left, bottom), (-150.0, -70.0));
    }

    #[test]
    fn native_ui_gimbal_drag_emits_real_move_and_jog_turn_stop() {
        let mut s = state();
        s.gimbal_pad = RectF::new(10.0, 10.0, 236.0, 236.0);
        let effects = s.pointer_down(128.0, 128.0);
        assert_eq!(effects, vec![Effect::Redraw]);
        assert_eq!(s.drag, Some(Drag::Gimbal));
        s.pointer_move(228.0, 128.0);
        assert!(s.gimbal_target.unwrap().0 > 0.0);
        let effects = s.pointer_up();
        assert!(effects.iter().any(|e| matches!(e, Effect::Command(UiCommand::Act { action, .. }) if action == "gimbal.move")));
        assert_eq!(s.drag, None);

        s.jog_mode = true;
        let effects = s.pointer_down(228.0, 128.0);
        assert!(effects.iter().any(|e| matches!(e, Effect::Command(UiCommand::Act { action, .. }) if action == "gimbal.turn")));
        let effects = s.pointer_up();
        assert!(effects.iter().any(|e| matches!(e, Effect::Command(UiCommand::Act { action, .. }) if action == "gimbal.stop")));
    }

    #[test]
    fn native_ui_state_commands_are_gated_and_readback_driven() {
        let mut s = state();
        let rect = RectF::new(0.0, 0.0, 100.0, 30.0);
        s.hits.push((Hit::Sleep, rect));
        let effects = s.pointer_down(5.0, 5.0);
        assert!(effects.iter().any(
            |e| matches!(e, Effect::Command(UiCommand::Act { action, .. }) if action == "sleep")
        ));
        assert!(!s.asleep);
        s.apply_command_finished(&effects_command(&effects), Err("asleep refused".into()));
        assert!(s.error.as_deref().unwrap_or("").contains("asleep refused"));
        assert!(!s.asleep);
        s.apply_state("sn:test", 14, &{
            let mut p = ProtoState::new(true);
            p.set("asleep", json!(true));
            p.set("gimbal.pan", json!(10.0));
            p.set("gimbal.tilt", json!(20.0));
            p.set("image.brightness", json!(55));
            p.set("image.frame_rate", json!(30));
            p.set("framing.auto_zoom", json!(true));
            p.set("exposure.mode", json!("manual"));
            p.set("exposure.time", json!(7800));
            p.set("tracking.mode", json!("normal"));
            p
        });
        assert!(s.asleep);
        assert_eq!(s.rev, Some(14));
        assert!(s.action("wake").is_some());
        s.hits.clear();
        s.hits.push((Hit::Sleep, rect));
        let effects = s.pointer_down(5.0, 5.0);
        assert!(effects.iter().any(
            |e| matches!(e, Effect::Command(UiCommand::Act { action, .. }) if action == "wake")
        ));
        assert!(s.field_disable_reason("zoom.field_of_view").is_some());
        s.disconnected("daemon gone");
        assert!(s.device_id.is_none());
        assert!(s.pan.is_none());
        assert!(s.field("gimbal.pan").is_none());
    }

    #[test]
    fn native_ui_apply_pending_readback_and_errors_stay_visible() {
        let mut s = state();
        s.brightness_draft = Some(70.0);
        assert!(s.brightness_dirty());
        assert!(s.hit_disabled_reason(Hit::ApplyBrightness).is_none());
        let effects = s.command_effect(UiCommand::Set {
            path: "image.brightness".into(),
            value: json!(70),
        });
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::Command(UiCommand::Set { .. })))
        );
        let mut proto = s.raw_state.clone().unwrap();
        proto.pending.insert("image.brightness".into(), json!(70));
        s.apply_state("sn:test", 15, &proto);
        assert!(!s.brightness_dirty());
        assert!(s.hit_disabled_reason(Hit::ApplyBrightness).is_some());
        proto.pending.clear();
        proto.set("image.brightness", json!(70));
        s.apply_state("sn:test", 16, &proto);
        assert_eq!(s.brightness_value(), Some(70.0));
        assert!(!s.brightness_dirty());
        assert!(s.field_disable_reason("image.frame_rate").as_deref() == Some("read-only"));
        let effects = s.command_effect(UiCommand::Act {
            action: "gimbal.move".into(),
            params: json!({"pan": 0, "tilt": 0}),
        });
        let command = effects_command(&effects);
        s.apply_command_finished(&command, Err("camera error".into()));
        assert!(s.error.as_deref().unwrap_or("").contains("camera error"));
        let effects = s.command_effect(UiCommand::GetState);
        s.apply_command_finished(&effects_command(&effects), Ok(()));
        assert!(s.error.is_none());
    }

    #[test]
    fn native_ui_preview_actions_gate_confirm_and_record_snapshot() {
        let mut s = state();
        let rect = RectF::new(0.0, 0.0, 100.0, 30.0);
        s.hits.push((Hit::PreviewStart, rect));
        s.hits.push((Hit::PreviewStop, rect));
        s.hits.push((Hit::PreviewSnapshot, rect));
        assert!(s.hit_disabled_reason(Hit::PreviewStart).is_none());
        assert!(s.hit_disabled_reason(Hit::PreviewStop).is_some());
        assert!(s.hit_disabled_reason(Hit::PreviewSnapshot).is_some());
        let effects = s.pointer_down(5.0, 5.0);
        assert_eq!(
            effects,
            vec![Effect::PreviewStart { confirmed: false }, Effect::Redraw]
        );

        s.preview.state = PreviewState::Running;
        s.preview.frames = 3;
        s.preview.pixels = vec![1, 2, 3, 4];
        s.preview.size = (1, 1);
        assert!(s.hit_disabled_reason(Hit::PreviewStart).is_some());
        assert!(s.hit_disabled_reason(Hit::PreviewStop).is_none());
        assert!(s.hit_disabled_reason(Hit::PreviewSnapshot).is_none());
        s.hits.clear();
        s.hits.push((Hit::PreviewSnapshot, rect));
        let effects = s.pointer_down(5.0, 5.0);
        assert_eq!(effects, vec![Effect::PreviewSnapshot, Effect::Redraw]);
        s.apply_preview_snapshot(Ok(PreviewSnapshotData {
            path: "C:\\snapshots\\snapshot-1.png".into(),
            width: 640,
            height: 480,
        }));
        assert_eq!(
            s.preview.snapshot.as_ref().map(|value| value.width),
            Some(640)
        );
        assert!(s.preview.snapshot_error.is_none());
        s.apply_preview_snapshot(Err("no decoded frame".into()));
        assert!(
            s.preview
                .snapshot_error
                .as_deref()
                .unwrap_or("")
                .contains("no decoded frame")
        );
        assert!(s.preview.snapshot.is_some());

        s.preview.state = PreviewState::Conflict;
        s.preview.conflict_apps = vec!["obs64.exe".into()];
        assert!(s.hit_disabled_reason(Hit::PreviewStart).is_none());
        s.hits.clear();
        s.hits.push((Hit::PreviewStart, rect));
        let effects = s.pointer_down(5.0, 5.0);
        assert_eq!(
            effects,
            vec![Effect::PreviewStart { confirmed: true }, Effect::Redraw]
        );
        assert!(s.hit_disabled_reason(Hit::PreviewSnapshot).is_some());

        s.preview.state = PreviewState::Asleep;
        s.asleep = true;
        assert_eq!(
            s.hit_disabled_reason(Hit::PreviewStart).as_deref(),
            Some("camera is asleep")
        );
        assert!(s.hit_disabled_reason(Hit::PreviewStop).is_none());

        s.asleep = false;
        s.preview.state = PreviewState::Idle;
        s.available = false;
        assert_eq!(
            s.hit_disabled_reason(Hit::PreviewStart).as_deref(),
            Some("camera unavailable")
        );
        s.available = true;
        s.preview.available = false;
        assert_eq!(
            s.hit_disabled_reason(Hit::PreviewStart).as_deref(),
            Some("preview is disabled by --no-preview")
        );
    }

    fn effects_command(effects: &[Effect]) -> UiCommand {
        effects
            .iter()
            .find_map(|e| match e {
                Effect::Command(c) => Some(c.clone()),
                _ => None,
            })
            .expect("command effect")
    }
}
