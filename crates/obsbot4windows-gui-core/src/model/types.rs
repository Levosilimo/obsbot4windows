use super::*;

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
    PreviewFormatMenu,
    PreviewFormatPreset(usize),
    PreviewDockToggle,
    PreviewPauseInactiveToggle,
    CompactToggle,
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
    NavGroupToggle(usize),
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
    ModalChoice(usize, usize),
    ModalStep(usize, i8),
    ModalClearField(usize),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewStopStage {
    PausingTracking,
    RestoringTracking,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewStopPlan {
    pub original_tracking: String,
    pub stage: PreviewStopStage,
    pub after: Option<UiCommand>,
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
    PreviewSetFormat {
        key: String,
    },
    PreferencesChanged,
    CompactModeChanged(bool),
    SetAutostart(bool),
    CopyText(String),
    OpenUrl(String),
    ExportProfile,
    ImportProfile,
    ChooseSleepBackground {
        upload: bool,
    },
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
