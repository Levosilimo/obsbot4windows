use crate::camera_check::CheckStatus;
use crate::model::{CommandSummary, ConnectionState, Hit, RestartWait, State, abbreviate};
use crate::preview::PreviewState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusSeverity {
    Error,
    Warning,
    Info,
    Ok,
}

impl StatusSeverity {
    pub fn rank(self) -> u8 {
        match self {
            StatusSeverity::Error => 0,
            StatusSeverity::Warning => 1,
            StatusSeverity::Info => 2,
            StatusSeverity::Ok => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatusAction {
    pub label: String,
    pub hit: Hit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatusItem {
    pub severity: StatusSeverity,
    pub title: String,
    pub detail: String,
    pub action: Option<StatusAction>,
}

fn item(
    severity: StatusSeverity,
    title: impl Into<String>,
    detail: impl Into<String>,
    action: Option<(&str, Hit)>,
) -> StatusItem {
    StatusItem {
        severity,
        title: title.into(),
        detail: detail.into(),
        action: action.map(|(label, hit)| StatusAction {
            label: label.into(),
            hit,
        }),
    }
}

pub fn status_items(state: &State) -> Vec<StatusItem> {
    if !state.is_connected() {
        return match &state.connection {
            ConnectionState::Connecting => vec![item(
                StatusSeverity::Warning,
                "Connecting to daemon",
                "Waiting for the daemon hello handshake.",
                None,
            )],
            ConnectionState::Disconnected(message) => vec![item(
                StatusSeverity::Error,
                "Daemon disconnected",
                abbreviate(&crate::errors::friendly_camera_error(message), 120),
                Some(("Refresh state", Hit::Refresh)),
            )],
            ConnectionState::Connected => Vec::new(),
        };
    }

    let mut items = Vec::new();
    if let Some(error) = state.error_text() {
        items.push(item(
            StatusSeverity::Error,
            "Last operation failed",
            abbreviate(&error, 120),
            None,
        ));
    }
    if let Some(error) = state.tray_error_text() {
        items.push(item(
            StatusSeverity::Error,
            "Tray command failed",
            abbreviate(&error, 120),
            None,
        ));
    }
    if state.device_id.is_none() {
        items.push(item(
            StatusSeverity::Warning,
            "No camera selected",
            "The daemon reports no supported camera.",
            Some(("Refresh state", Hit::Refresh)),
        ));
        return sort_items(items);
    }
    if let Some(wait) = &state.restart_wait {
        items.push(restart_item(state, wait));
    }
    if let Some(device) = &state.device
        && (device.model == "unknown"
            || format!("{:?}", device.support)
                .to_lowercase()
                .contains("unsupported"))
    {
        items.push(item(
            StatusSeverity::Warning,
            "Unsupported camera model",
            format!(
                "Model {} may have limited controls; only described settings are shown.",
                device.model
            ),
            None,
        ));
    }
    if state
        .devices
        .iter()
        .any(|device| device.replaced_by.is_some())
    {
        items.push(item(
            StatusSeverity::Warning,
            "Camera re-identifying",
            "A USB identity hand-over is in progress; the camera will reappear shortly.",
            Some(("Refresh state", Hit::Refresh)),
        ));
    }
    if !state.available {
        items.push(item(
            StatusSeverity::Error,
            "Camera unavailable",
            if state.restart_wait.is_some() {
                "Waiting for the restarted camera to reconnect."
            } else {
                "The camera is not available; waiting for it to recover."
            },
            Some(("Refresh state", Hit::Refresh)),
        ));
    }
    if state.asleep {
        items.push(item(
            StatusSeverity::Warning,
            "Camera asleep",
            "Wake it before changing settings; some writes are ignored while asleep.",
            Some(("Wake camera", Hit::Sleep)),
        ));
    }
    items.extend(preview_items(state));
    if state.on_air && !state.preview.is_active() {
        if state.on_air_apps.is_empty() {
            items.push(item(
                StatusSeverity::Info,
                "Camera on air",
                "Another application is streaming the camera.",
                None,
            ));
        } else {
            items.push(item(
                StatusSeverity::Warning,
                "Camera held by another application",
                format!(
                    "On air in: {}",
                    abbreviate(&state.on_air_apps.join(", "), 96)
                ),
                None,
            ));
        }
    }
    if !state.pending.is_empty() {
        let paths: Vec<String> = state.pending.iter().cloned().collect();
        items.push(item(
            StatusSeverity::Warning,
            "Pending changes",
            abbreviate(
                &format!("Waiting for readback: {}", described_leaves(state, paths)),
                120,
            ),
            Some(("Refresh state", Hit::Refresh)),
        ));
    }
    if let Some(target) = &state.command_in_flight {
        items.push(item(
            StatusSeverity::Info,
            "Command in flight",
            format!("Waiting for {target}"),
            None,
        ));
    }
    if let Some(command) = &state.last_command {
        items.push(command_item(command));
    }
    if let Some(report) = state.camera_check_report() {
        let pass = report
            .rows
            .iter()
            .filter(|row| row.status == CheckStatus::Pass)
            .count();
        let warn = report
            .rows
            .iter()
            .filter(|row| matches!(row.status, CheckStatus::Warn | CheckStatus::Skip))
            .count();
        let fail = report
            .rows
            .iter()
            .filter(|row| row.status == CheckStatus::Fail)
            .count();
        let severity = match report.overall {
            CheckStatus::Pass => StatusSeverity::Ok,
            CheckStatus::Fail => StatusSeverity::Error,
            CheckStatus::Warn | CheckStatus::Skip => StatusSeverity::Warning,
            CheckStatus::Pending | CheckStatus::Running => StatusSeverity::Info,
        };
        items.push(item(
            severity,
            format!(
                "Camera check #{} {}",
                report.check_id,
                report.overall.label()
            ),
            format!(
                "pass {pass} · warn/skip {warn} · fail {fail} · {} ms",
                report.duration_ms
            ),
            Some(("Run check", Hit::DiagnosticsRunCheck)),
        ));
    }
    if items.is_empty()
        || items
            .iter()
            .all(|item| item.severity == StatusSeverity::Info && item.title == "Last command")
    {
        items.push(ready_item(state));
    }
    sort_items(items)
}

fn described_leaves(state: &State, paths: Vec<String>) -> String {
    let mut labels: Vec<String> = paths
        .iter()
        .map(|path| {
            state
                .field(path)
                .map(|field| field.label.clone())
                .unwrap_or_else(|| path.clone())
        })
        .collect();
    labels.sort_by_key(|label| label.to_lowercase());
    labels.dedup();
    labels.join(", ")
}

fn sort_items(mut items: Vec<StatusItem>) -> Vec<StatusItem> {
    items.sort_by_key(|item| item.severity.rank());
    items
}

fn ready_item(state: &State) -> StatusItem {
    let firmware = state.firmware().unwrap_or("—");
    let name = state.device_name().unwrap_or("camera");
    let usb = state.usb_id().unwrap_or_else(|| "—".into());
    item(
        StatusSeverity::Ok,
        "Camera ready",
        format!("{name} · firmware {firmware} · USB {usb}"),
        None,
    )
}

fn restart_item(state: &State, wait: &RestartWait) -> StatusItem {
    let elapsed = state.clock_ms.saturating_sub(wait.started_ms);
    let remaining = crate::model::RESTART_EXPECTED_MS.saturating_sub(elapsed) / 1000;
    let stage = if wait.saw_unavailable {
        format!("camera unavailable; about {remaining} s left to reappear")
    } else if state.available {
        format!("accepted; waiting for the camera to restart (about {remaining} s)")
    } else {
        format!("camera unavailable; about {remaining} s left")
    };
    item(
        StatusSeverity::Warning,
        "Camera restarting",
        format!("{} changed; {stage}.", abbreviate(&wait.label, 48)),
        Some(("Refresh state", Hit::Refresh)),
    )
}

fn preview_items(state: &State) -> Vec<StatusItem> {
    let mut items = Vec::new();
    match state.preview.state {
        PreviewState::Running => {
            let format = state
                .preview
                .format
                .as_ref()
                .map(|format| format.line())
                .unwrap_or_else(|| "starting".into());
            items.push(item(
                StatusSeverity::Info,
                "Preview live",
                format!(
                    "{format} · {:.1} fps · {} frames",
                    state.preview.measured_fps, state.preview.frames
                ),
                Some(("Stop preview", Hit::PreviewStop)),
            ));
        }
        PreviewState::Starting => items.push(item(
            StatusSeverity::Info,
            "Preview starting",
            "Waiting for the first frame.",
            Some(("Stop preview", Hit::PreviewStop)),
        )),
        PreviewState::Stopping => items.push(item(
            StatusSeverity::Info,
            "Preview stopping",
            "Releasing the camera source.",
            None,
        )),
        PreviewState::Conflict => {
            let apps = if state.preview.conflict_apps.is_empty() {
                state.on_air_apps.clone()
            } else {
                state.preview.conflict_apps.clone()
            };
            let detail = if apps.is_empty() {
                state
                    .preview
                    .message
                    .as_deref()
                    .map(crate::errors::friendly_camera_error)
                    .unwrap_or_else(|| "Another application is holding the camera.".into())
            } else {
                format!(
                    "Another application is using the camera: {}",
                    apps.join(", ")
                )
            };
            items.push(item(
                StatusSeverity::Warning,
                "Preview conflict",
                abbreviate(&detail, 120),
                Some(("Open preview", Hit::OpenPreview)),
            ));
        }
        PreviewState::Error => items.push(item(
            StatusSeverity::Error,
            "Preview failed",
            abbreviate(
                &state
                    .preview
                    .message
                    .as_deref()
                    .map(crate::errors::friendly_camera_error)
                    .unwrap_or_else(|| "The preview could not run.".into()),
                120,
            ),
            Some(("Open preview", Hit::OpenPreview)),
        )),
        PreviewState::Asleep | PreviewState::Unavailable | PreviewState::Idle => {}
    }
    if state.preview.stalled && state.preview.state == PreviewState::Running {
        items.push(item(
            StatusSeverity::Warning,
            "Preview stalled",
            "No new preview frame arrived recently.",
            Some(("Stop preview", Hit::PreviewStop)),
        ));
    }
    if let Some(error) = &state.preview.snapshot_error {
        items.push(item(
            StatusSeverity::Error,
            "Snapshot failed",
            abbreviate(error, 120),
            Some(("Open preview", Hit::OpenPreview)),
        ));
    }
    items
}

fn command_item(command: &CommandSummary) -> StatusItem {
    if command.ok {
        item(
            StatusSeverity::Info,
            "Last command ok",
            abbreviate(&command.target, 120),
            None,
        )
    } else {
        item(
            StatusSeverity::Error,
            "Last command failed",
            format!(
                "{}: {}",
                abbreviate(&command.target, 48),
                abbreviate(
                    &crate::errors::friendly_camera_error(
                        command.message.as_deref().unwrap_or("error")
                    ),
                    88
                )
            ),
            None,
        )
    }
}
