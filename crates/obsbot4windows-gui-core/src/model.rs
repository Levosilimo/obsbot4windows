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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Theme,
    Sleep,
    StopTracking,
    TrackingMode(usize),
    Center,
    GimbalStop,
    JogToggle,
    ApplyBrightness,
    FrameRate(u32),
    AutoZoom,
    ExposureMinus,
    ExposurePlus,
    Refresh,
    OpenPreview,
    OpenGimbal,
    PreviewStart,
    PreviewStop,
    PreviewSnapshot,
    OverlayToggle,
    OverlaySelect(OverlayTarget),
    OverlayGrip(OverlayHandle),
    OverlayApply,
    OverlayReset,
    OverlayCancel,
    UpdateCheck,
    UpdateInstall,
    ApplyExposure,
    Nav(usize),
    OverviewReset,
    FieldToggle(usize),
    FieldChoice(usize, usize),
    FieldStep(usize, i8),
    FieldEdit(usize),
    FieldApply(usize),
    FieldClear(usize),
    ActionRun(usize),
    ActionChoice(usize, usize, usize),
    ActionParamEdit(usize, usize),
    ActionParamStep(usize, usize, i8),
    ActionParamClear(usize, usize),
    ModalConfirm,
    ModalCancel,
    ModalField(usize),
    DiagnosticsAutostart,
    DiagnosticsCopyReport,
    DiagnosticsCopyLog,
    DiagnosticsOpenLink(usize),
    DiagnosticsExportProfile,
    DiagnosticsImportProfile,
    DiagnosticsRunCheck,
    DiagnosticsCancelCheck,
    DiagnosticsCopyCheckReport,
    ExportSupportBundle,
    CopySupportBundlePath,
    BrightnessSlider,
    GimbalPad,
    ContextMenuItem(usize),
    SettingsSearch,
    SettingsScopeCommon,
    SettingsScopeAll,
    SettingsModifiedOnly,
    SettingsClear,
    SectionToggle(usize),
    DirtyFocus(usize),
    DirtyReset(usize),
    UndoLastChange,
    ProfileApply,
    ProfileExportCurrent,
    ProfileRestartApply,
    ProfileRestartSkip,
    ProfileCancel,
    CardSaveCurrent(CardKind),
    CardRecall(CardKind, u32),
    CardRename(CardKind, u32),
    CardDelete(CardKind, u32),
    CardSetMode(CardKind, u32),
    CardThumbnail(CardKind, u32),
    CardClearThumbnails,
    CardAdvancedToggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    Gimbal,
    Brightness,
    Overlay,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UiCommand {
    Set { path: String, value: Value },
    Act { action: String, params: Value },
    GetState,
}

impl UiCommand {
    pub fn label(&self) -> String {
        match self {
            UiCommand::Set { path, value } => format!("set {path}={}", format_json_value(value)),
            UiCommand::Act { action, params } => {
                if params.as_object().is_some_and(|p| p.is_empty()) {
                    format!("do {action}")
                } else {
                    format!("do {action} {params}")
                }
            }
            UiCommand::GetState => "refresh state".into(),
        }
    }

    pub fn path(&self) -> Option<&str> {
        match self {
            UiCommand::Set { path, .. } => Some(path),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TooltipView {
    pub text: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContextEntry {
    pub label: String,
    pub hit: Hit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenuState {
    pub target: Hit,
    pub x: f32,
    pub y: f32,
    pub entries: Vec<ContextEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityEvent {
    pub timestamp_ms: u64,
    pub kind: String,
    pub message: String,
}

impl ActivityEvent {
    pub fn line(&self) -> String {
        format!("{} {} {}", self.timestamp_ms, self.kind, self.message)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandSummary {
    pub target: String,
    pub ok: bool,
    pub message: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestartWait {
    pub started_ms: u64,
    pub target: String,
    pub label: String,
    pub saw_unavailable: bool,
    pub display_second: u64,
}

pub const RESTART_EXPECTED_MS: u64 = 30_000;
pub const RESTART_MAX_WAIT_MS: u64 = 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportBundleOutcome {
    pub path: String,
    pub bytes: usize,
    pub created_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UndoChange {
    pub path: String,
    pub label: String,
    pub previous: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PendingUndo {
    pub path: String,
    pub label: String,
    pub previous: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    ThemeChanged(bool),
    PreviewStart {
        confirmed: bool,
    },
    PreviewStop,
    PreviewSnapshot,
    SetAutostart(bool),
    CopyText(String),
    OpenUrl(String),
    ExportProfile,
    ImportProfile,
    SaveCameraCheckReport(String),
    ExportSupportBundle,
    CheckForUpdates,
    InstallUpdate,
    CaptureCardThumbnail {
        kind: CardKind,
        key: u32,
        cache_key: String,
    },
    ClearCardThumbnails,
    Redraw,
    Command(UiCommand),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x <= self.x + self.w && y <= self.y + self.h
    }
}

pub struct GimbalMapping;

impl GimbalMapping {
    fn extents(range: &GimbalRange) -> (f32, f32) {
        (
            range.pan_min.abs().max(range.pan_max.abs()).max(1.0),
            range.tilt_min.abs().max(range.tilt_max.abs()).max(1.0),
        )
    }

    pub fn pan_tilt_at(pad: RectF, x: f32, y: f32, range: &GimbalRange) -> (f32, f32) {
        let cx = pad.x + pad.w * 0.5;
        let cy = pad.y + pad.h * 0.5;
        let available = (pad.w * 0.5 - 18.0).max(1.0);
        let (pan_extent, tilt_extent) = Self::extents(range);
        let pan = ((x - cx) / available * pan_extent).clamp(range.pan_min, range.pan_max);
        let tilt = (-(y - cy) / available * tilt_extent).clamp(range.tilt_min, range.tilt_max);
        (pan, tilt)
    }

    pub fn marker_at(pad: RectF, pan: f32, tilt: f32, range: &GimbalRange) -> (f32, f32) {
        let cx = pad.x + pad.w * 0.5;
        let cy = pad.y + pad.h * 0.5;
        let available = (pad.w * 0.5 - 18.0).max(1.0);
        let (pan_extent, tilt_extent) = Self::extents(range);
        (
            cx + (pan / pan_extent) * available,
            cy - (tilt / tilt_extent) * available,
        )
    }
}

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
            Hit::Theme | Hit::Refresh | Hit::OpenPreview | Hit::OpenGimbal | Hit::JogToggle => None,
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

    pub fn pointer_move(&mut self, x: f32, y: f32) -> Vec<Effect> {
        self.pointer = (x, y);
        if self.drag.is_some() || self.modal.is_some() || self.context_menu.is_some() {
            self.tooltip = None;
        }
        match self.drag {
            Some(Drag::Gimbal) => {
                if self.jog_mode {
                    if let Some(speeds) = self.gimbal_speeds_at(x, y) {
                        let changed = self.gimbal_turn_speeds.is_none_or(|(p, t)| {
                            (p - speeds.0).abs() > 0.4 || (t - speeds.1).abs() > 0.4
                        });
                        self.gimbal_turn_speeds = Some(speeds);
                        if changed && self.gimbal_turn_speeds != self.last_turn_speeds {
                            self.last_turn_speeds = Some(speeds);
                            return self.turn_command(speeds);
                        }
                    }
                } else if let Some(range) = self.gimbal_range() {
                    let (pan, tilt) = GimbalMapping::pan_tilt_at(self.gimbal_pad, x, y, &range);
                    self.gimbal_target = Some((round_tenth(pan), round_tenth(tilt)));
                }
            }
            Some(Drag::Brightness) => self.move_brightness(x),
            Some(Drag::Overlay) => self.overlay_pointer_move(x, y),
            None => {
                let next = self.hit_at(x, y, true);
                if next != self.hover {
                    self.hover = next;
                    self.hover_since = None;
                    self.tooltip = None;
                }
            }
        }
        vec![Effect::Redraw]
    }

    pub fn pointer_move_at(&mut self, x: f32, y: f32, now_ms: u64) -> Vec<Effect> {
        let effects = self.pointer_move(x, y);
        if self.drag.is_none()
            && self.modal.is_none()
            && self.context_menu.is_none()
            && self.hover.is_some()
            && self.hover_since.is_none()
        {
            self.hover_since = Some(now_ms);
        }
        effects
    }

    pub fn tooltip_tick(&mut self, now_ms: u64) -> Vec<Effect> {
        if self.drag.is_some() || self.context_menu.is_some() {
            self.tooltip = None;
            return vec![Effect::Redraw];
        }
        let Some(hit) = self.hover else {
            self.tooltip = None;
            return vec![Effect::Redraw];
        };
        if self.hover_since.is_none_or(|since| now_ms < since + 650) {
            return Vec::new();
        }
        let text = crate::a11y::hit_tooltip(self, hit);
        if text.is_empty() {
            self.tooltip = None;
            return vec![Effect::Redraw];
        }
        let (x, y) = self.pointer;
        self.tooltip = Some(TooltipView { text, x, y });
        vec![Effect::Redraw]
    }

    pub(crate) fn hide_tooltip(&mut self) {
        self.tooltip = None;
        self.hover_since = None;
        if let Some(hit) = self.hover {
            let _ = hit;
        }
    }

    pub(crate) fn close_context_menu(&mut self) -> Vec<Effect> {
        if self.context_menu.is_some() {
            self.context_menu = None;
            self.focus = None;
            self.focus_visible = false;
            return vec![Effect::Redraw];
        }
        Vec::new()
    }

    fn hit_at(&self, x: f32, y: f32, include_disabled: bool) -> Option<Hit> {
        if !self.a11y_hits.is_empty() {
            return self
                .a11y_hits
                .iter()
                .rev()
                .find(|(_, rect, disabled)| (include_disabled || !*disabled) && rect.contains(x, y))
                .map(|(hit, _, _)| *hit);
        }
        self.hits
            .iter()
            .rev()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(hit, _)| *hit)
    }

    pub fn pointer_right_down(&mut self, x: f32, y: f32) -> Vec<Effect> {
        self.hide_tooltip();
        if self.modal.is_some() {
            return self.close_context_menu();
        }
        self.pointer = (x, y);
        let Some(hit) = self.hit_at(x, y, false) else {
            return self.close_context_menu();
        };
        if matches!(hit, Hit::ContextMenuItem(_)) {
            return self.close_context_menu();
        }
        let entries = self.context_entries(hit);
        if entries.is_empty() {
            return self.close_context_menu();
        }
        let menu_x = x.min((self.client_w - 280.0).max(12.0)).max(12.0);
        let menu_y = y
            .min((self.client_h - 40.0 - entries.len() as f32 * 30.0).max(12.0))
            .max(12.0);
        self.context_menu = Some(ContextMenuState {
            target: hit,
            x: menu_x,
            y: menu_y,
            entries,
        });
        self.focus = Some(Hit::ContextMenuItem(0));
        self.focus_visible = true;
        vec![Effect::Redraw]
    }

    fn context_entries(&self, target: Hit) -> Vec<ContextEntry> {
        let candidates: Vec<Hit> = match target {
            Hit::FieldToggle(index)
            | Hit::FieldChoice(index, _)
            | Hit::FieldStep(index, _)
            | Hit::FieldEdit(index)
            | Hit::FieldApply(index)
            | Hit::FieldClear(index) => self
                .hits
                .iter()
                .map(|(hit, _)| *hit)
                .filter(|hit| match hit {
                    Hit::FieldToggle(other)
                    | Hit::FieldChoice(other, _)
                    | Hit::FieldStep(other, _)
                    | Hit::FieldEdit(other)
                    | Hit::FieldApply(other)
                    | Hit::FieldClear(other) => *other == index,
                    _ => false,
                })
                .collect(),
            Hit::ActionRun(index)
            | Hit::ActionChoice(index, _, _)
            | Hit::ActionParamEdit(index, _)
            | Hit::ActionParamStep(index, _, _)
            | Hit::ActionParamClear(index, _) => self
                .hits
                .iter()
                .map(|(hit, _)| *hit)
                .filter(|hit| match hit {
                    Hit::ActionRun(other)
                    | Hit::ActionChoice(other, _, _)
                    | Hit::ActionParamEdit(other, _)
                    | Hit::ActionParamStep(other, _, _)
                    | Hit::ActionParamClear(other, _) => *other == index,
                    _ => false,
                })
                .collect(),
            Hit::GimbalPad => vec![Hit::Center, Hit::GimbalStop, Hit::JogToggle, Hit::GimbalPad],
            Hit::BrightnessSlider => vec![Hit::BrightnessSlider, Hit::ApplyBrightness],
            Hit::PreviewStart | Hit::PreviewStop | Hit::PreviewSnapshot => {
                vec![Hit::PreviewStart, Hit::PreviewStop, Hit::PreviewSnapshot]
            }
            Hit::DiagnosticsAutostart | Hit::DiagnosticsCopyReport | Hit::DiagnosticsCopyLog => {
                vec![
                    Hit::DiagnosticsAutostart,
                    Hit::DiagnosticsCopyReport,
                    Hit::DiagnosticsCopyLog,
                ]
            }
            other => vec![other],
        };
        let mut entries: Vec<ContextEntry> = Vec::new();
        let mut ordered = candidates;
        if !ordered.contains(&target) {
            ordered.insert(0, target);
        }
        for hit in ordered {
            if self.hit_disabled_reason(hit).is_some() {
                continue;
            }
            let label = crate::a11y::hit_name(self, hit);
            if label.is_empty() || entries.iter().any(|entry| entry.label == label) {
                continue;
            }
            entries.push(ContextEntry { label, hit });
        }
        entries
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> Vec<Effect> {
        self.pointer = (x, y);
        self.hide_tooltip();
        self.settings_search_focus = false;
        self.focus_visible = false;
        if self.context_menu.is_some() {
            let clicked = self
                .hits
                .iter()
                .rev()
                .find(|(hit, rect)| matches!(hit, Hit::ContextMenuItem(_)) && rect.contains(x, y))
                .map(|(hit, _)| *hit);
            return match clicked {
                Some(hit) => self.activate_hit(hit),
                None => self.close_context_menu(),
            };
        }
        if self.modal.is_some() {
            let clicked = self
                .hits
                .iter()
                .rev()
                .find(|(hit, rect)| {
                    matches!(
                        hit,
                        Hit::ModalConfirm
                            | Hit::ModalCancel
                            | Hit::ModalField(_)
                            | Hit::ProfileApply
                            | Hit::ProfileExportCurrent
                            | Hit::ProfileRestartApply
                            | Hit::ProfileRestartSkip
                            | Hit::ProfileCancel
                    ) && rect.contains(x, y)
                })
                .map(|(hit, _)| *hit);
            return match clicked {
                Some(hit) => {
                    self.focus = Some(hit);
                    self.apply_panel_hit(hit)
                }
                None => vec![Effect::Redraw],
            };
        }
        if self.gimbal_pad.contains(x, y) && !matches!(self.drag, Some(Drag::Gimbal)) {
            if self.jog_mode {
                if let Some(reason) = self.action_disable_reason("gimbal.turn") {
                    return self.fail_local(reason);
                }
                if let Some(speeds) = self.gimbal_speeds_at(x, y) {
                    self.drag = Some(Drag::Gimbal);
                    self.focus = Some(Hit::GimbalPad);
                    self.gimbal_turn_speeds = Some(speeds);
                    self.last_turn_speeds = Some(speeds);
                    return self.turn_command(speeds);
                }
            } else {
                if let Some(reason) = self.action_disable_reason("gimbal.move") {
                    return self.fail_local(reason);
                }
                if let Some(range) = self.gimbal_range() {
                    self.drag = Some(Drag::Gimbal);
                    self.focus = Some(Hit::GimbalPad);
                    let (pan, tilt) = GimbalMapping::pan_tilt_at(self.gimbal_pad, x, y, &range);
                    self.gimbal_target = Some((round_tenth(pan), round_tenth(tilt)));
                    return vec![Effect::Redraw];
                }
            }
        }
        if self.brightness_slider.contains(x, y) && self.drag != Some(Drag::Gimbal) {
            if let Some(reason) = self.field_disable_reason("image.brightness") {
                return self.fail_local(reason);
            }
            self.drag = Some(Drag::Brightness);
            self.focus = Some(Hit::BrightnessSlider);
            self.move_brightness(x);
            return vec![Effect::Redraw];
        }
        let clicked = self
            .hits
            .iter()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(hit, _)| *hit);
        if let Some(Hit::OverlayGrip(handle)) = clicked {
            self.focus = Some(clicked.unwrap_or(Hit::OverlayToggle));
            return self.overlay_handle_down(handle, x, y);
        }
        match clicked {
            Some(hit) => {
                self.focus = Some(hit);
                self.apply_hit(hit)
            }
            None => {
                self.focus = None;
                vec![Effect::Redraw]
            }
        }
    }

    pub fn pointer_up(&mut self) -> Vec<Effect> {
        let effects = match (self.drag, self.jog_mode) {
            (Some(Drag::Gimbal), true) => {
                self.gimbal_turn_speeds = None;
                self.last_turn_speeds = None;
                self.stop_gimbal_effects()
            }
            (Some(Drag::Overlay), _) => self.overlay_pointer_up(),
            (Some(Drag::Gimbal), false) => match self.gimbal_target {
                Some((pan, tilt)) => {
                    if let Some(reason) = self.action_disable_reason("gimbal.move") {
                        self.fail_local(reason)
                    } else {
                        self.command_effect(UiCommand::Act {
                            action: "gimbal.move".into(),
                            params: json!({"pan": number(pan as f64), "tilt": number(tilt as f64)}),
                        })
                    }
                }
                None => vec![Effect::Redraw],
            },
            _ => vec![Effect::Redraw],
        };
        self.drag = None;
        self.gimbal_target = None;
        self.gimbal_turn_speeds = None;
        effects
    }

    pub fn set_high_contrast(&mut self, enabled: bool) {
        self.high_contrast = enabled;
    }

    pub fn set_system_theme(&mut self, dark: bool) {
        self.dark = dark;
    }

    fn modal_scope_hit(hit: Hit) -> bool {
        matches!(
            hit,
            Hit::ModalConfirm
                | Hit::ModalCancel
                | Hit::ModalField(_)
                | Hit::ProfileApply
                | Hit::ProfileExportCurrent
                | Hit::ProfileRestartApply
                | Hit::ProfileRestartSkip
                | Hit::ProfileCancel
        )
    }

    pub fn focus_order(&self) -> Vec<Hit> {
        let modal = self.modal.is_some();
        let mut seen: Vec<Hit> = Vec::new();
        for (hit, _, disabled) in &self.a11y_hits {
            if *disabled {
                continue;
            }
            if Self::modal_scope_hit(*hit) != modal {
                continue;
            }
            if Self::modal_scope_hit(*hit) && !modal {
                continue;
            }
            if !seen.contains(hit) {
                seen.push(*hit);
            }
        }
        seen
    }

    fn a11y_rect(&self, hit: Hit) -> Option<RectF> {
        self.a11y_hits
            .iter()
            .find(|(candidate, _, _)| *candidate == hit)
            .map(|(_, rect, _)| *rect)
    }

    fn ensure_focus_visible(&mut self) {
        let Some(hit) = self.focus else {
            return;
        };
        let Some(rect) = self.a11y_rect(hit) else {
            return;
        };
        let viewport = self.scroll_rect;
        if viewport.w <= 0.0 || viewport.h <= 0.0 || self.scroll_max <= 0.0 {
            return;
        }
        if rect.y < viewport.y {
            self.scroll = (self.scroll - (viewport.y - rect.y) - 12.0).max(0.0);
        } else if rect.y + rect.h > viewport.y + viewport.h {
            let overflow = rect.y + rect.h - (viewport.y + viewport.h);
            self.scroll = (self.scroll + overflow + 12.0).min(self.scroll_max);
        }
    }

    pub fn focus_hit(&mut self, hit: Hit, visible: bool) -> Vec<Effect> {
        if self.hit_disabled_reason(hit).is_some() {
            return Vec::new();
        }
        self.focus = Some(hit);
        self.focus_visible = visible;
        self.ensure_focus_visible();
        vec![Effect::Redraw]
    }

    pub fn restore_focus(&mut self) {
        let restored = self.focus_restore.take();
        let valid = restored.is_some_and(|hit| {
            self.a11y_hits
                .iter()
                .any(|(candidate, _, disabled)| *candidate == hit && !*disabled)
        });
        if valid {
            self.focus = restored;
        } else {
            self.focus = self.focus_order().first().copied();
        }
        self.focus_visible = true;
        self.ensure_focus_visible();
    }

    pub(crate) fn move_focus(&mut self, backwards: bool) -> Vec<Effect> {
        if let Some(menu) = self.context_menu.as_ref() {
            let count = menu.entries.len();
            if count == 0 {
                return vec![Effect::Redraw];
            }
            let current = match self.focus {
                Some(Hit::ContextMenuItem(index)) => index.min(count - 1),
                _ => 0,
            };
            let next = if backwards {
                (current + count - 1) % count
            } else {
                (current + 1) % count
            };
            self.focus = Some(Hit::ContextMenuItem(next));
            self.focus_visible = true;
            return vec![Effect::Redraw];
        }
        if let Some(ModalState::Editor(editor)) = self.modal.as_mut() {
            let field_count = editor.fields.len();
            let order_len = field_count + 2;
            let current = match self.focus {
                Some(Hit::ModalField(index)) if index < field_count => index,
                Some(Hit::ModalCancel) => field_count,
                Some(Hit::ModalConfirm) => field_count + 1,
                _ => 0,
            };
            let next = if backwards {
                (current + order_len - 1) % order_len
            } else {
                (current + 1) % order_len
            };
            if next < field_count {
                editor.focus = next;
                self.focus = Some(Hit::ModalField(next));
            } else if next == field_count {
                self.focus = Some(Hit::ModalCancel);
            } else {
                self.focus = Some(Hit::ModalConfirm);
            }
            self.focus_visible = true;
            return vec![Effect::Redraw];
        }
        if let Some(ModalState::ProfileImport(import)) = self.modal.clone() {
            let order: Vec<Hit> = match import.phase {
                crate::profile::ImportPhase::Preview => {
                    vec![
                        Hit::ProfileCancel,
                        Hit::ProfileExportCurrent,
                        Hit::ProfileApply,
                    ]
                }
                crate::profile::ImportPhase::ConfirmRestart => {
                    vec![Hit::ProfileRestartSkip, Hit::ProfileRestartApply]
                }
                crate::profile::ImportPhase::Applying => Vec::new(),
                _ => vec![Hit::ProfileCancel],
            };
            if order.is_empty() {
                return vec![Effect::Redraw];
            }
            let current = self
                .focus
                .and_then(|focus| order.iter().position(|hit| *hit == focus));
            let next = match (current, backwards) {
                (Some(index), false) => (index + 1) % order.len(),
                (Some(index), true) => (index + order.len() - 1) % order.len(),
                (None, false) => 0,
                (None, true) => order.len() - 1,
            };
            self.focus = Some(order[next]);
            self.focus_visible = true;
            return vec![Effect::Redraw];
        }
        if self.modal.is_some() {
            self.focus = if self.focus == Some(Hit::ModalConfirm) {
                Some(Hit::ModalCancel)
            } else {
                Some(Hit::ModalConfirm)
            };
            self.focus_visible = true;
            return vec![Effect::Redraw];
        }
        let order = self.focus_order();
        if order.is_empty() {
            self.focus = None;
            return vec![Effect::Redraw];
        }
        self.focus_visible = true;
        let index = self
            .focus
            .and_then(|hit| order.iter().position(|candidate| *candidate == hit));
        let next = match (index, backwards) {
            (Some(index), false) => (index + 1) % order.len(),
            (Some(index), true) => (index + order.len() - 1) % order.len(),
            (None, false) => 0,
            (None, true) => order.len() - 1,
        };
        self.focus = Some(order[next]);
        self.ensure_focus_visible();
        vec![Effect::Redraw]
    }

    pub fn activate_hit(&mut self, hit: Hit) -> Vec<Effect> {
        if let Hit::ContextMenuItem(index) = hit {
            let entry = self
                .context_menu
                .take()
                .and_then(|menu| menu.entries.get(index).cloned());
            self.focus = None;
            self.focus_visible = false;
            let Some(entry) = entry else {
                return vec![Effect::Redraw];
            };
            return self.activate_hit(entry.hit);
        }
        if let Some(reason) = self.hit_disabled_reason(hit) {
            return self.fail_local(reason);
        }
        self.focus = Some(hit);
        self.focus_visible = true;
        match hit {
            Hit::BrightnessSlider => {
                let Some(value) = self.brightness_value() else {
                    return self.fail_local("brightness value unavailable".into());
                };
                if !self.brightness_dirty() {
                    return vec![Effect::Redraw];
                }
                self.command_effect(UiCommand::Set {
                    path: "image.brightness".into(),
                    value: number(value),
                })
            }
            Hit::GimbalPad => {
                let target = self.gimbal_target.or_else(|| {
                    self.pan
                        .zip(self.tilt)
                        .map(|(pan, tilt)| (round_tenth(pan), round_tenth(tilt)))
                });
                let Some((pan, tilt)) = target else {
                    return vec![Effect::Redraw];
                };
                self.action_command(
                    "gimbal.move",
                    json!({"pan": number(pan as f64), "tilt": number(tilt as f64)}),
                )
            }
            other => self.apply_hit(other),
        }
    }

    pub(crate) fn nudge_brightness(&mut self, direction: f64) -> Vec<Effect> {
        let Some(field) = self.field("image.brightness").cloned() else {
            return vec![Effect::Redraw];
        };
        let (min, max, step) = number_range(&field);
        let current = self.brightness_value().unwrap_or(min);
        let next = snap(current + direction * step, min, max, step);
        self.brightness_draft = Some(next);
        self.last_event = format!("brightness draft {next}");
        vec![Effect::Redraw]
    }

    pub(crate) fn nudge_gimbal(&mut self, dx: f32, dy: f32) -> Vec<Effect> {
        let Some(range) = self.gimbal_range() else {
            return vec![Effect::Redraw];
        };
        let current = self.gimbal_target.or_else(|| {
            self.pan
                .zip(self.tilt)
                .map(|(pan, tilt)| (round_tenth(pan), round_tenth(tilt)))
        });
        let (pan, tilt) = current.unwrap_or((0.0, 0.0));
        let next_pan = (pan + dx).clamp(range.pan_min, range.pan_max);
        let next_tilt = (tilt + dy).clamp(range.tilt_min, range.tilt_max);
        self.gimbal_target = Some((round_tenth(next_pan), round_tenth(next_tilt)));
        vec![Effect::Redraw]
    }

    pub fn press_key(&mut self, key: char) -> Vec<Effect> {
        if self.modal.is_some() {
            return self.char_input(key);
        }
        if key == 'l' || key == 'L' {
            self.dark = !self.dark;
            vec![Effect::ThemeChanged(self.dark), Effect::Redraw]
        } else {
            Vec::new()
        }
    }

    fn move_brightness(&mut self, x: f32) {
        let Some(field) = self.field("image.brightness") else {
            return;
        };
        let (min, max, step) = number_range(field);
        let slider = self.brightness_slider;
        let fraction = ((x - (slider.x + 8.0)) / 130.0).clamp(0.0, 1.0);
        let raw = min + f64::from(fraction) * (max - min);
        let value = snap(raw, min, max, step);
        self.brightness_draft = Some(value);
    }

    fn gimbal_speeds_at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let range = self.gimbal_range()?;
        let pad = self.gimbal_pad;
        let cx = pad.x + pad.w * 0.5;
        let cy = pad.y + pad.h * 0.5;
        let available = (pad.w * 0.5 - 18.0).max(1.0);
        let pan = range.turn_pan?;
        let tilt = range.turn_tilt?;
        let pan_speed = ((x - cx) / available * pan.1.abs())
            .clamp(pan.0, pan.1)
            .round();
        let tilt_speed = (-(y - cy) / available * tilt.1.abs())
            .clamp(tilt.0, tilt.1)
            .round();
        Some((pan_speed, tilt_speed))
    }

    fn turn_command(&mut self, speeds: (f32, f32)) -> Vec<Effect> {
        if self.gimbal_turn_speeds.is_none() {
            return vec![Effect::Redraw];
        }
        if let Some(reason) = self.action_disable_reason("gimbal.turn") {
            return self.fail_local(reason);
        }
        self.command_effect(UiCommand::Act {
            action: "gimbal.turn".into(),
            params: json!({"pan_speed": number(speeds.0 as f64), "tilt_speed": number(speeds.1 as f64)}),
        })
    }

    fn stop_gimbal_effects(&mut self) -> Vec<Effect> {
        if let Some(reason) = self.action_disable_reason("gimbal.stop") {
            return self.fail_local(reason);
        }
        self.command_effect(UiCommand::Act {
            action: "gimbal.stop".into(),
            params: json!({}),
        })
    }

    fn apply_hit(&mut self, hit: Hit) -> Vec<Effect> {
        if hit != Hit::Theme
            && hit != Hit::OpenPreview
            && hit != Hit::OpenGimbal
            && let Some(reason) = self.hit_disabled_reason(hit)
        {
            return self.fail_local(reason);
        }
        if matches!(
            hit,
            Hit::Nav(_)
                | Hit::OverviewReset
                | Hit::FieldToggle(_)
                | Hit::FieldChoice(_, _)
                | Hit::FieldStep(_, _)
                | Hit::FieldEdit(_)
                | Hit::FieldApply(_)
                | Hit::FieldClear(_)
                | Hit::ActionRun(_)
                | Hit::ActionChoice(_, _, _)
                | Hit::ActionParamEdit(_, _)
                | Hit::ActionParamStep(_, _, _)
                | Hit::ActionParamClear(_, _)
                | Hit::ModalConfirm
                | Hit::ModalCancel
                | Hit::ModalField(_)
                | Hit::SettingsSearch
                | Hit::SettingsScopeCommon
                | Hit::SettingsScopeAll
                | Hit::SettingsModifiedOnly
                | Hit::SettingsClear
                | Hit::SectionToggle(_)
                | Hit::DirtyFocus(_)
                | Hit::DirtyReset(_)
                | Hit::UndoLastChange
                | Hit::DiagnosticsExportProfile
                | Hit::DiagnosticsImportProfile
                | Hit::DiagnosticsRunCheck
                | Hit::DiagnosticsCancelCheck
                | Hit::DiagnosticsCopyCheckReport
                | Hit::ProfileApply
                | Hit::ProfileExportCurrent
                | Hit::ProfileRestartApply
                | Hit::ProfileRestartSkip
                | Hit::ProfileCancel
                | Hit::CardSaveCurrent(_)
                | Hit::CardRecall(_, _)
                | Hit::CardRename(_, _)
                | Hit::CardDelete(_, _)
                | Hit::CardSetMode(_, _)
                | Hit::CardThumbnail(_, _)
                | Hit::CardClearThumbnails
                | Hit::CardAdvancedToggle
        ) {
            return self.apply_panel_hit(hit);
        }
        match hit {
            Hit::ContextMenuItem(_) => return vec![Effect::Redraw],
            Hit::BrightnessSlider | Hit::GimbalPad => {
                self.focus = Some(hit);
                self.focus_visible = true;
                return vec![Effect::Redraw];
            }
            Hit::Theme => {
                self.dark = !self.dark;
                return vec![Effect::ThemeChanged(self.dark), Effect::Redraw];
            }
            Hit::Sleep => {
                let action = if self.asleep { "wake" } else { "sleep" };
                return self.action_command(action, json!({}));
            }
            Hit::StopTracking => {
                return self.command_effect(UiCommand::Set {
                    path: "tracking.mode".into(),
                    value: json!("static"),
                });
            }
            Hit::TrackingMode(index) => {
                let Some(mode) = self.tracking_modes.get(index).cloned() else {
                    return vec![Effect::Redraw];
                };
                if self.tracking.as_deref() == Some(mode.as_str()) {
                    self.last_event = format!("tracking.mode already {mode}");
                    return vec![Effect::Redraw];
                }
                return self.command_effect(UiCommand::Set {
                    path: "tracking.mode".into(),
                    value: json!(mode),
                });
            }
            Hit::Center => {
                return self.action_command("gimbal.move", json!({"pan": 0, "tilt": 0}));
            }
            Hit::GimbalStop => {
                return self.action_command("gimbal.stop", json!({}));
            }
            Hit::JogToggle => {
                self.jog_mode = !self.jog_mode;
                self.last_event = if self.jog_mode {
                    "jog mode on: drag to turn".into()
                } else {
                    "jog mode off: drag to move".into()
                };
            }
            Hit::ApplyBrightness => {
                let Some(value) = self.brightness_value() else {
                    return self.fail_local("brightness value unavailable".into());
                };
                if !self.brightness_dirty() {
                    return vec![Effect::Redraw];
                }
                return self.command_effect(UiCommand::Set {
                    path: "image.brightness".into(),
                    value: number(value),
                });
            }
            Hit::FrameRate(fps) => {
                if self
                    .field("image.frame_rate")
                    .and_then(FieldView::number)
                    .is_some_and(|current| (current - f64::from(fps)).abs() < 1e-9)
                {
                    self.last_event = format!("image.frame_rate already {fps}");
                    return vec![Effect::Redraw];
                }
                return self.command_effect(UiCommand::Set {
                    path: "image.frame_rate".into(),
                    value: number(f64::from(fps)),
                });
            }
            Hit::AutoZoom => {
                let Some(current) = self.field("framing.auto_zoom").and_then(FieldView::boolean)
                else {
                    return self.fail_local("auto zoom value unavailable".into());
                };
                return self.command_effect(UiCommand::Set {
                    path: "framing.auto_zoom".into(),
                    value: json!(!current),
                });
            }
            Hit::ExposureMinus | Hit::ExposurePlus => {
                let Some(field) = self.field("exposure.time") else {
                    return self.fail_local("exposure field unavailable".into());
                };
                let (min, max, step) = number_range(field);
                let Some(current) = self.exposure_value() else {
                    return self.fail_local("exposure value unavailable".into());
                };
                let delta = if hit == Hit::ExposureMinus {
                    -step
                } else {
                    step
                };
                let next = snap(current + delta, min, max, step);
                self.exposure_draft = Some(next);
                self.last_event = format!("exposure draft {next} µs");
            }
            Hit::ApplyExposure => {
                let Some(value) = self.exposure_value() else {
                    return self.fail_local("exposure value unavailable".into());
                };
                if !self.exposure_dirty() {
                    return vec![Effect::Redraw];
                }
                return self.command_effect(UiCommand::Set {
                    path: "exposure.time".into(),
                    value: number(value),
                });
            }
            Hit::Refresh => {
                return self.command_effect(UiCommand::GetState);
            }
            Hit::OpenPreview => self.last_event = "open preview".into(),
            Hit::OpenGimbal => self.last_event = "open gimbal pad".into(),
            Hit::PreviewStart => {
                let confirmed = self.preview.state == PreviewState::Conflict;
                self.last_event = if confirmed {
                    "starting preview anyway".into()
                } else {
                    "starting preview".into()
                };
                return vec![Effect::PreviewStart { confirmed }, Effect::Redraw];
            }
            Hit::PreviewStop => {
                self.last_event = if self.preview.state.is_blocked() {
                    "clearing preview block".into()
                } else {
                    "stopping preview".into()
                };
                return vec![Effect::PreviewStop, Effect::Redraw];
            }
            Hit::PreviewSnapshot => {
                self.last_event = "saving preview snapshot".into();
                return vec![Effect::PreviewSnapshot, Effect::Redraw];
            }
            Hit::OverlayToggle => return self.overlay_toggle(),
            Hit::OverlaySelect(target) => return self.overlay_select_target(target),
            Hit::OverlayGrip(handle) => {
                self.focus = Some(Hit::OverlayGrip(handle));
                self.focus_visible = true;
                return vec![Effect::Redraw];
            }
            Hit::OverlayApply => return self.overlay_apply(),
            Hit::OverlayReset | Hit::OverlayCancel => return self.overlay_reset(),
            Hit::UpdateCheck => {
                if let Some(reason) = self.update_check_disable_reason() {
                    return self.fail_local(reason);
                }
                self.update_check_started();
                return vec![Effect::CheckForUpdates, Effect::Redraw];
            }
            Hit::UpdateInstall => {
                if let Some(reason) = self.update_install_disable_reason() {
                    return self.fail_local(reason);
                }
                let Some(version) = self.update.available_version().map(str::to_string) else {
                    return self.fail_local("no update available; check for updates first".into());
                };
                self.update_download_started(version);
                return vec![Effect::InstallUpdate, Effect::Redraw];
            }
            Hit::DiagnosticsAutostart => {
                let next = !self.diagnostics.autostart;
                self.last_event = format!("setting Start with Windows to {next}");
                return vec![Effect::SetAutostart(next), Effect::Redraw];
            }
            Hit::DiagnosticsCopyReport => {
                self.last_event = "copied sanitized device report".into();
                return vec![
                    Effect::CopyText(self.diagnostics.report.clone()),
                    Effect::Redraw,
                ];
            }
            Hit::DiagnosticsCopyLog => {
                self.last_event = "copied log tail".into();
                return vec![
                    Effect::CopyText(self.diagnostics.log_tail.clone()),
                    Effect::Redraw,
                ];
            }
            Hit::ExportSupportBundle => {
                self.last_event = "building support bundle".into();
                return vec![Effect::ExportSupportBundle, Effect::Redraw];
            }
            Hit::CopySupportBundlePath => {
                let Some(path) = self.support_bundle_path().map(str::to_string) else {
                    return self.fail_local("no support bundle exported yet".into());
                };
                self.last_event = "copied support bundle path".into();
                return vec![Effect::CopyText(path), Effect::Redraw];
            }
            Hit::DiagnosticsOpenLink(index) => {
                let Some(url) = self.diagnostics.link(index) else {
                    return self.fail_local("project link unavailable".into());
                };
                let url = url.to_string();
                self.last_event = format!("opening {url}");
                return vec![Effect::OpenUrl(url), Effect::Redraw];
            }
            Hit::Nav(_)
            | Hit::OverviewReset
            | Hit::FieldToggle(_)
            | Hit::FieldChoice(_, _)
            | Hit::FieldStep(_, _)
            | Hit::FieldEdit(_)
            | Hit::FieldApply(_)
            | Hit::FieldClear(_)
            | Hit::ActionRun(_)
            | Hit::ActionChoice(_, _, _)
            | Hit::ActionParamEdit(_, _)
            | Hit::ActionParamStep(_, _, _)
            | Hit::ActionParamClear(_, _)
            | Hit::ModalConfirm
            | Hit::ModalCancel
            | Hit::ModalField(_)
            | Hit::SettingsSearch
            | Hit::SettingsScopeCommon
            | Hit::SettingsScopeAll
            | Hit::SettingsModifiedOnly
            | Hit::SettingsClear
            | Hit::SectionToggle(_)
            | Hit::DirtyFocus(_)
            | Hit::DirtyReset(_)
            | Hit::UndoLastChange
            | Hit::DiagnosticsExportProfile
            | Hit::DiagnosticsImportProfile
            | Hit::DiagnosticsRunCheck
            | Hit::DiagnosticsCancelCheck
            | Hit::DiagnosticsCopyCheckReport
            | Hit::ProfileApply
            | Hit::ProfileExportCurrent
            | Hit::ProfileRestartApply
            | Hit::ProfileRestartSkip
            | Hit::ProfileCancel
            | Hit::CardSaveCurrent(_)
            | Hit::CardRecall(_, _)
            | Hit::CardRename(_, _)
            | Hit::CardDelete(_, _)
            | Hit::CardSetMode(_, _)
            | Hit::CardThumbnail(_, _)
            | Hit::CardClearThumbnails
            | Hit::CardAdvancedToggle => return self.apply_panel_hit(hit),
        }
        vec![Effect::Redraw]
    }

    fn action_command(&mut self, action: &str, params: Value) -> Vec<Effect> {
        if let Some(reason) = self.action_disabled(action) {
            return self.fail_local(reason);
        }
        if self.action(action).is_none() {
            return self.fail_local(format!("{action} is not supported by this camera"));
        }
        self.command_effect(UiCommand::Act {
            action: action.into(),
            params,
        })
    }

    pub fn command_effect(&mut self, command: UiCommand) -> Vec<Effect> {
        self.error = None;
        self.last_event = format!("sending {}", command.label());
        if let Some((target, label)) = self.restart_target(&command) {
            let second = self.restart_remaining_ms().unwrap_or(RESTART_EXPECTED_MS) / 1000;
            self.restart_wait = Some(RestartWait {
                started_ms: self.clock_ms,
                target,
                label,
                saw_unavailable: false,
                display_second: second,
            });
        }
        if !self.undo_in_flight {
            self.pending_undo = None;
            if let UiCommand::Set { path, .. } = &command
                && let Some(previous) = self
                    .raw_state
                    .as_ref()
                    .and_then(|state| state.at(path))
                    .cloned()
            {
                let label = self
                    .field(path)
                    .map(|field| field.label.clone())
                    .unwrap_or_else(|| path.clone());
                self.pending_undo = Some(PendingUndo {
                    path: path.clone(),
                    label,
                    previous,
                });
            }
        }
        vec![Effect::Command(command), Effect::Redraw]
    }

    pub fn undo_reason(&self) -> Option<String> {
        let undo = self.settings_undo.as_ref()?;
        let Some(field) = self.field(&undo.path) else {
            return Some("setting is no longer available".into());
        };
        if let Some(reason) = self.field_disable_reason(&undo.path) {
            return Some(reason);
        }
        match crate::editor::parse_setting_draft(field, &undo.previous) {
            Ok(_) => None,
            Err(message) => Some(format!("previous value is no longer valid: {message}")),
        }
    }

    pub fn undo_change(&self) -> Option<&UndoChange> {
        self.settings_undo.as_ref()
    }

    pub fn clear_session_undo(&mut self) {
        self.settings_undo = None;
        self.pending_undo = None;
        self.undo_in_flight = false;
    }

    pub fn set_settings_query(&mut self, query: String) -> Vec<Effect> {
        self.settings_query = query;
        vec![Effect::Redraw]
    }

    pub fn apply_diagnostics(&mut self, data: DiagnosticsData) {
        self.diagnostics = data;
    }

    pub fn apply_support_bundle_saved(&mut self, path: String, bytes: usize, created_at_ms: u64) {
        self.support_bundle = Some(SupportBundleOutcome {
            path: path.clone(),
            bytes,
            created_at_ms,
        });
        self.last_event = format!("support bundle saved {path}");
        self.error = None;
        self.record_event("support bundle exported");
    }

    pub fn apply_support_bundle_failed(&mut self, message: String) {
        self.error = Some(format!("support bundle export failed: {message}"));
        self.record_event(format!("support bundle failed: {message}"));
    }

    pub fn update_check_disable_reason(&self) -> Option<String> {
        self.update
            .busy()
            .then(|| "update already in progress".to_string())
    }

    pub fn update_install_disable_reason(&self) -> Option<String> {
        if let Some(reason) = self.update_check_disable_reason() {
            return Some(reason);
        }
        self.update
            .available_version()
            .is_none()
            .then(|| "no update available; check for updates first".to_string())
    }

    pub fn update_check_started(&mut self) {
        self.error = None;
        self.update.check_started();
        self.last_event = "checking for updates".into();
        self.record_event("update check started");
    }

    pub fn apply_update_check_finished(&mut self, result: Result<Option<UpdateManifest>, String>) {
        let event = match &result {
            Ok(Some(manifest)) => format!("update check result {}", manifest.version),
            Ok(None) => "update check up to date".into(),
            Err(message) => format!("update check failed: {message}"),
        };
        self.update.check_finished(result);
        self.last_event = event.clone();
        self.record_event(event);
    }

    pub fn update_download_started(&mut self, version: impl Into<String>) {
        let version = version.into();
        self.update.download_started(version.clone());
        self.last_event = format!("downloading update {version}");
        self.record_event(format!("update download started {version}"));
    }

    pub fn apply_update_progress(&mut self, downloaded: u64, total: Option<u64>) {
        self.update.download_progress(downloaded, total);
        self.last_event = self.update.summary();
    }

    pub fn update_verify_started(&mut self, version: impl Into<String>) {
        let version = version.into();
        self.update.verify_started(version.clone());
        self.last_event = format!("verifying update {version}");
        self.record_event(format!("update verify started {version}"));
    }

    pub fn update_install_started(&mut self, version: impl Into<String>) {
        let version = version.into();
        self.update.install_started(version.clone());
        self.last_event = format!("installing update {version}");
        self.record_event(format!("update install started {version}"));
    }

    pub fn apply_update_installed(&mut self, version: impl Into<String>) {
        let version = version.into();
        self.update.installed(version.clone());
        self.last_event = format!("update {version} installed");
        self.record_event(format!("update installed {version}"));
    }

    pub fn apply_update_failed(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.error = Some(format!("update failed: {message}"));
        self.update.failed(message.clone());
        self.last_event = format!("update failed: {message}");
        self.record_event(format!("update failed: {message}"));
    }

    pub fn support_bundle_path(&self) -> Option<&str> {
        self.support_bundle
            .as_ref()
            .map(|bundle| bundle.path.as_str())
    }

    pub fn record_shell_event(&mut self, event: impl Into<String>) {
        let event = event.into();
        self.last_event = event.clone();
        self.record_event(event);
    }

    pub(crate) fn record_event(&mut self, event: impl Into<String>) {
        let message = event.into();
        let kind = activity_kind(&message);
        self.events.push(ActivityEvent {
            timestamp_ms: self.clock_ms,
            kind: kind.to_string(),
            message,
        });
        if self.events.len() > 40 {
            let overflow = self.events.len() - 40;
            self.events.drain(..overflow);
        }
    }

    pub fn restart_wait_active(&self) -> bool {
        self.restart_wait.is_some()
    }

    pub fn restart_remaining_ms(&self) -> Option<u64> {
        let wait = self.restart_wait.as_ref()?;
        let elapsed = self.clock_ms.saturating_sub(wait.started_ms);
        Some(RESTART_EXPECTED_MS.saturating_sub(elapsed))
    }

    pub fn restart_wait_label(&self) -> Option<&str> {
        self.restart_wait.as_ref().map(|wait| wait.label.as_str())
    }

    pub fn restart_tick(&mut self, now: u64) -> bool {
        self.clock_ms = now;
        let Some(mut wait) = self.restart_wait.take() else {
            return false;
        };
        let elapsed = now.saturating_sub(wait.started_ms);
        if elapsed >= RESTART_MAX_WAIT_MS {
            self.record_event("camera restart wait ended");
            return true;
        }
        let second = RESTART_EXPECTED_MS.saturating_sub(elapsed) / 1000;
        let changed = second != wait.display_second;
        wait.display_second = second;
        self.restart_wait = Some(wait);
        changed
    }

    pub(crate) fn observe_restart_state(&mut self) {
        let Some(wait) = self.restart_wait.as_mut() else {
            return;
        };
        if !self.available {
            wait.saw_unavailable = true;
        } else if wait.saw_unavailable {
            self.restart_wait = None;
            self.record_event("camera reconnected after restart");
        }
    }

    fn restart_target(&self, command: &UiCommand) -> Option<(String, String)> {
        match command {
            UiCommand::Set { path, .. } => {
                let field = self.field(path)?;
                field
                    .warnings
                    .iter()
                    .any(|warning| warning == "restart")
                    .then(|| (path.clone(), field.label.clone().to_lowercase()))
            }
            UiCommand::Act { action, .. } => {
                let action_view = self.action(action)?;
                action_view
                    .warning
                    .iter()
                    .any(|warning| warning == "restart")
                    .then(|| (action.clone(), action_view.label.clone().to_lowercase()))
            }
            UiCommand::GetState => None,
        }
    }

    fn command_target(&self, command: &UiCommand) -> String {
        match command {
            UiCommand::Set { path, .. } => self
                .field(path)
                .map(|field| field.label.clone())
                .unwrap_or_else(|| path.clone()),
            UiCommand::Act { action, .. } => self
                .action(action)
                .map(|action| action.label.clone())
                .unwrap_or_else(|| action.clone()),
            UiCommand::GetState => "refresh state".into(),
        }
    }

    pub(crate) fn fail_local(&mut self, reason: String) -> Vec<Effect> {
        self.error = Some(reason.clone());
        self.last_event = reason.clone();
        self.record_event(format!("error: {reason}"));
        vec![Effect::Redraw]
    }

    pub(crate) fn fail_local_public(&mut self, reason: String) -> Vec<Effect> {
        self.fail_local(reason)
    }

    pub fn set_clock_ms(&mut self, now_ms: u64) {
        self.clock_ms = now_ms;
    }

    pub fn apply_command_started(&mut self, command: &UiCommand) {
        self.error = None;
        self.last_event = format!("sending {}", command.label());
        self.command_in_flight = Some(self.command_target(command));
        let label = command.label();
        self.record_event(format!("send {label}"));
    }

    pub fn apply_command_finished(&mut self, command: &UiCommand, result: Result<(), String>) {
        self.command_in_flight = None;
        let target = self.command_target(command);
        let failed_target = self.restart_wait.as_ref().map(|wait| wait.target.clone());
        let ok = result.is_ok();
        let message = result.as_ref().err().cloned();
        if !ok && failed_target.as_deref() == Some(target.as_str()) {
            self.restart_wait = None;
        }
        self.last_command = Some(CommandSummary {
            target: target.clone(),
            ok,
            message,
        });
        self.overlay_command_finished(command, &result);
        let profile_handled = self.profile_command_finished(command, &result);
        if profile_handled {
            return;
        }
        let recall_handled =
            self.card_recall_command_finished(command, result.clone(), self.clock_ms);
        if recall_handled {
            return;
        }
        if self
            .card_command_pending
            .as_ref()
            .is_some_and(|pending| pending.command == *command)
        {
            let _ = self.card_command_finished(command, result, self.clock_ms);
            return;
        }
        let check_handled =
            self.camera_check_command_finished(command, result.clone(), self.clock_ms);
        if check_handled {
            return;
        }
        match result {
            Ok(()) => {
                self.error = None;
                self.last_event = format!("{} ok", command.label());
                let label = command.label();
                self.record_event(format!("ok {label}"));
                if self.undo_in_flight {
                    self.undo_in_flight = false;
                    self.settings_undo = None;
                    self.pending_undo = None;
                } else if let UiCommand::Set { path, value } = command
                    && let Some(pending) = self.pending_undo.take()
                    && &pending.path == path
                    && &pending.previous != value
                {
                    self.settings_undo = Some(UndoChange {
                        path: pending.path,
                        label: pending.label,
                        previous: pending.previous,
                    });
                }
            }
            Err(message) => {
                self.error = Some(format!("{} failed: {message}", command.label()));
                self.last_event = format!("{} failed", command.label());
                let label = command.label();
                self.record_event(format!("failed {label}: {message}"));
                self.pending_undo = None;
                self.undo_in_flight = false;
            }
        }
    }

    pub fn apply_command_error(&mut self, command: &UiCommand, message: &str) {
        self.apply_command_finished(command, Err(message.to_string()));
    }

    pub fn field_display(&self, path: &str) -> String {
        self.field(path)
            .map(FieldView::value_text)
            .unwrap_or_else(|| "—".into())
    }

    pub fn on_air_text(&self) -> String {
        if self.on_air {
            let apps = self.on_air_apps.join(", ");
            if apps.is_empty() {
                "On air".into()
            } else {
                format!("On air: {apps}")
            }
        } else {
            "Not streaming".into()
        }
    }

    pub fn pending_text(&self) -> String {
        if self.pending.is_empty() {
            "No pending writes".into()
        } else {
            format!(
                "Pending: {}",
                self.pending.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        }
    }

    pub fn unread_text(&self) -> String {
        if self.unread.is_empty() {
            "No unread leaves".into()
        } else {
            format!(
                "Unread: {}",
                self.unread.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connection == ConnectionState::Connected
    }

    pub fn gimbal_range(&self) -> Option<GimbalRange> {
        let action = self.action("gimbal.move")?;
        let pan = action.params.get("pan")?;
        let tilt = action.params.get("tilt")?;
        let turn = self.action("gimbal.turn");
        let turn_params = turn.map(|a| &a.params);
        Some(GimbalRange {
            pan_min: pan.min? as f32,
            pan_max: pan.max? as f32,
            tilt_min: tilt.min? as f32,
            tilt_max: tilt.max? as f32,
            turn_pan: turn_params
                .and_then(|p| p.get("pan_speed"))
                .and_then(|p| p.min.zip(p.max))
                .map(|(a, b)| (a as f32, b as f32)),
            turn_tilt: turn_params
                .and_then(|p| p.get("tilt_speed"))
                .and_then(|p| p.min.zip(p.max))
                .map(|(a, b)| (a as f32, b as f32)),
        })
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
