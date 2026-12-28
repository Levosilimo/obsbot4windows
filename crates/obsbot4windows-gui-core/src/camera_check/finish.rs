use super::*;
use crate::model::{Effect, State};
impl State {
    pub(super) fn camera_check_finish(
        &mut self,
        mut run: CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) {
        for (index, row) in run.rows.iter_mut().enumerate() {
            if matches!(row.status, CheckStatus::Pending | CheckStatus::Running) {
                row.status = CheckStatus::Skip;
                row.detail = if run.cancelled {
                    "cancelled".into()
                } else if row.detail.trim().is_empty() {
                    "not reached".into()
                } else {
                    row.detail.clone()
                };
                row.duration_ms = now.saturating_sub(run.row_started[index]);
            }
        }
        let any_fail = run.rows.iter().any(|row| row.status == CheckStatus::Fail);
        let any_warn = run.rows.iter().any(|row| row.status == CheckStatus::Warn);
        let any_pass = run.rows.iter().any(|row| row.status == CheckStatus::Pass);
        let overall = if any_fail {
            CheckStatus::Fail
        } else if run.cancelled || any_warn {
            CheckStatus::Warn
        } else if any_pass {
            CheckStatus::Pass
        } else {
            CheckStatus::Skip
        };
        let (pass, warn, fail) = run.summary_counts();
        let report = CameraCheckReport {
            check_id: run.check_id,
            model: self.device.as_ref().map(|device| device.model.clone()),
            name: self.device.as_ref().map(|device| device.name.clone()),
            firmware: self
                .device
                .as_ref()
                .and_then(|device| device.firmware.clone()),
            started_asleep: run.started_asleep,
            started_pose: run.started_pose.clone(),
            final_pose: self.current_pose(),
            saved_tracking_mode: run.saved_tracking_mode.clone(),
            tracking_restored: run.tracking_restored,
            cancelled: run.cancelled,
            overall,
            duration_ms: now.saturating_sub(run.started_at_ms),
            rows: run.rows.clone(),
        };
        let json = report.to_json_pretty();
        self.record_event(format!(
            "camera check #{} finished: {} · pass {pass} · warn/skip {warn} · fail {fail}",
            report.check_id,
            report.overall.label()
        ));
        self.last_event = format!(
            "camera check #{} finished: {}",
            report.check_id,
            report.overall.label()
        );
        self.camera_check_report = Some(report);
        self.camera_check = None;
        effects.push(Effect::SaveCameraCheckReport(json));
        effects.push(Effect::Redraw);
    }
}
