use crate::model::UiCommand;
use serde::Serialize;

pub const COMMAND_TIMEOUT_MS: u64 = 8_000;
pub const PREVIEW_MEASURE_MS: u64 = 1_000;
pub const PREVIEW_STOP_TIMEOUT_MS: u64 = 3_000;
pub const GIMBAL_TIMEOUT_MS: u64 = 5_000;
pub(crate) const POSE_TOLERANCE: f32 = 3.0;

pub(crate) const DEVICE_ROW: usize = 0;
pub(crate) const AWAKE_ROW: usize = 1;
pub(crate) const IDENTITY_ROW: usize = 2;
pub(crate) const USB_ROW: usize = 3;
pub(crate) const PREVIEW_ROW: usize = 4;
pub(crate) const FPS_ROW: usize = 5;
pub(crate) const CENTER_ROW: usize = 6;
pub(crate) const STOP_ROW: usize = 7;
pub(crate) const RESTORE_ROW: usize = 8;
pub(crate) const CLEANUP_ROW: usize = 9;

pub(crate) const ROW_LABELS: [&str; 10] = [
    "Device, model and availability",
    "Camera awake and reachable",
    "Identity, firmware and state read",
    "USB facts summary",
    "Preview open, first frame and on-air presence",
    "Measured preview FPS and frame health",
    "Gimbal moves to center and live pose settles",
    "Gimbal stop",
    "Starting pose restored",
    "Cleanup: preview stopped, gimbal stopped, tracking restored",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Pending,
    Running,
    Pass,
    Warn,
    Fail,
    Skip,
}

impl CheckStatus {
    pub fn label(self) -> &'static str {
        match self {
            CheckStatus::Pending => "pending",
            CheckStatus::Running => "running",
            CheckStatus::Pass => "pass",
            CheckStatus::Warn => "warn",
            CheckStatus::Fail => "fail",
            CheckStatus::Skip => "skip",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PoseReport {
    pub pan: f32,
    pub tilt: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CameraCheckRow {
    pub id: String,
    pub label: String,
    pub status: CheckStatus,
    pub detail: String,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CameraCheckReport {
    pub check_id: u64,
    pub model: Option<String>,
    pub name: Option<String>,
    pub firmware: Option<String>,
    pub started_asleep: bool,
    pub started_pose: Option<PoseReport>,
    pub final_pose: Option<PoseReport>,
    pub saved_tracking_mode: Option<String>,
    pub tracking_restored: Option<bool>,
    pub cancelled: bool,
    pub overall: CheckStatus,
    pub duration_ms: u64,
    pub rows: Vec<CameraCheckRow>,
}

impl CameraCheckReport {
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    pub fn to_text(&self) -> String {
        let mut text = format!(
            "Camera check #{} overall {} ({} ms)\n",
            self.check_id,
            self.overall.label(),
            self.duration_ms
        );
        text.push_str(&format!(
            "model {} firmware {} started asleep {} cancelled {}\n",
            self.model.as_deref().unwrap_or("?"),
            self.firmware.as_deref().unwrap_or("?"),
            self.started_asleep,
            self.cancelled
        ));
        if let Some(pose) = &self.started_pose {
            text.push_str(&format!(
                "started pose pan {:.1} tilt {:.1} final {}\n",
                pose.pan,
                pose.tilt,
                self.final_pose
                    .as_ref()
                    .map(|p| format!("pan {:.1} tilt {:.1}", p.pan, p.tilt))
                    .unwrap_or_else(|| "?".into())
            ));
        }
        for row in &self.rows {
            text.push_str(&format!(
                "[{}] {} - {} ({} ms)\n",
                row.status.label(),
                row.label,
                row.detail,
                row.duration_ms
            ));
        }
        text
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckPhase {
    PreviewWait,
    PreviewMeasure,
    PreviewStopWait,
    PreviewStopTrackingWait,
    TrackingStopWait,
    GimbalCenterWait,
    GimbalCenterSettle,
    GimbalStopWait,
    RestoreMoveWait,
    RestoreSettle,
    FinalStopWait,
    TrackingRestoreWait,
    CleanupPreviewWait,
    CleanupRestoreWait,
    CleanupRestoreSettle,
    CleanupStopWait,
    Done,
}

#[derive(Clone, Debug)]
pub struct CameraCheckRun {
    pub check_id: u64,
    pub started_at_ms: u64,
    pub rows: Vec<CameraCheckRow>,
    pub phase: CheckPhase,
    pub awaiting: Option<UiCommand>,
    pub step_started_ms: u64,
    pub started_asleep: bool,
    pub started_pose: Option<PoseReport>,
    pub saved_tracking_mode: Option<String>,
    pub tracking_touched: bool,
    pub stop_preview_cleanup: bool,
    pub tracking_restored: Option<bool>,
    pub preview_used: bool,
    pub preview_first_frame_at_ms: Option<u64>,
    pub gimbal_touched: bool,
    pub cancelled: bool,
    pub cleanup_reason: Option<String>,
    pub row_started: [u64; 10],
}

impl CameraCheckRun {
    pub fn row(&self, index: usize) -> Option<&CameraCheckRow> {
        self.rows.get(index)
    }

    pub fn summary_counts(&self) -> (usize, usize, usize) {
        let pass = self
            .rows
            .iter()
            .filter(|row| row.status == CheckStatus::Pass)
            .count();
        let warn = self
            .rows
            .iter()
            .filter(|row| matches!(row.status, CheckStatus::Warn | CheckStatus::Skip))
            .count();
        let fail = self
            .rows
            .iter()
            .filter(|row| row.status == CheckStatus::Fail)
            .count();
        (pass, warn, fail)
    }
}

pub(super) fn initial_rows() -> Vec<CameraCheckRow> {
    ROW_LABELS
        .iter()
        .enumerate()
        .map(|(index, label)| CameraCheckRow {
            id: format!("row{}", index + 1),
            label: (*label).into(),
            status: CheckStatus::Pending,
            detail: String::new(),
            duration_ms: 0,
        })
        .collect()
}
