mod commands;
mod finish;
mod gimbal;
mod run;
mod types;

pub use types::*;

use crate::model::{Effect, State, UiCommand};
impl State {
    pub fn camera_check_active(&self) -> bool {
        self.camera_check.is_some()
    }

    pub fn camera_check_run(&self) -> Option<&CameraCheckRun> {
        self.camera_check.as_ref()
    }

    pub fn camera_check_report(&self) -> Option<&CameraCheckReport> {
        self.camera_check_report.as_ref()
    }

    pub fn camera_check_gate(&self) -> Option<String> {
        if self.camera_check.is_some() {
            return Some("camera check already running".into());
        }
        if let Some(reason) = self.base_disable_reason() {
            return Some(reason);
        }
        if self.asleep {
            return Some("camera is asleep; wake it before running the camera check".into());
        }
        if self.preview.is_active() {
            return Some("stop preview before running the camera check".into());
        }
        None
    }

    pub fn start_camera_check(&mut self, now: u64) -> Vec<Effect> {
        if let Some(reason) = self.camera_check_gate() {
            return self.fail_local(reason);
        }
        self.camera_check_counter += 1;
        let check_id = self.camera_check_counter;
        let mut effects = Vec::new();
        let mut run = CameraCheckRun {
            check_id,
            started_at_ms: now,
            rows: initial_rows(),
            phase: CheckPhase::PreviewWait,
            awaiting: None,
            step_started_ms: now,
            started_asleep: self.asleep,
            started_pose: self.current_pose(),
            saved_tracking_mode: self.current_tracking_mode(),
            tracking_touched: false,
            stop_preview_cleanup: false,
            tracking_restored: None,
            preview_used: false,
            preview_first_frame_at_ms: None,
            gimbal_touched: false,
            cancelled: false,
            cleanup_reason: None,
            row_started: [now; 10],
        };
        self.record_event(format!("camera check #{} starting", check_id));
        self.last_event = format!("camera check #{check_id} starting");
        effects.push(Effect::Redraw);
        self.camera_check_evaluate_initial(&mut run, now);
        if let Some(run) = self.camera_check_after_initial(run, now, &mut effects) {
            self.camera_check = Some(run);
        }
        effects
    }

    pub fn camera_check_tick(&mut self, now: u64) -> Vec<Effect> {
        self.clock_ms = now;
        let Some(mut run) = self.camera_check.take() else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        let mut changed = false;
        loop {
            if let Some(command) = run.awaiting.clone() {
                if now.saturating_sub(run.step_started_ms) >= COMMAND_TIMEOUT_MS {
                    run.awaiting = None;
                    let error = format!("timed out after {COMMAND_TIMEOUT_MS} ms");
                    self.record_event(format!(
                        "camera check #{} command timed out: {}",
                        run.check_id,
                        command.label()
                    ));
                    match self.camera_check_command_result(
                        run,
                        &command,
                        Err(error),
                        now,
                        &mut effects,
                    ) {
                        (Some(next), _) => {
                            run = next;
                            changed = true;
                            continue;
                        }
                        (None, _) => return effects,
                    }
                } else {
                    break;
                }
            }
            let before = run.phase;
            match run.phase {
                CheckPhase::PreviewWait => {
                    self.camera_check_tick_preview_wait(&mut run, now, &mut effects)
                }
                CheckPhase::PreviewMeasure => {
                    self.camera_check_tick_preview_measure(&mut run, now, &mut effects)
                }
                CheckPhase::PreviewStopWait => {
                    if !self.preview.is_active()
                        || now.saturating_sub(run.step_started_ms) >= PREVIEW_STOP_TIMEOUT_MS
                    {
                        match self.camera_check_begin_gimbal(run, now, &mut effects) {
                            Some(next) => run = next,
                            None => return effects,
                        }
                        changed = true;
                        continue;
                    }
                }
                CheckPhase::GimbalCenterSettle => {
                    self.camera_check_tick_center_settle(&mut run, now, &mut effects)
                }
                CheckPhase::RestoreSettle => {
                    self.camera_check_tick_restore_settle(&mut run, now, &mut effects)
                }
                CheckPhase::CleanupPreviewWait => {
                    if !self.preview.is_active()
                        || now.saturating_sub(run.step_started_ms) >= PREVIEW_STOP_TIMEOUT_MS
                    {
                        match self.camera_check_cleanup_gimbal(run, now, &mut effects) {
                            Some(next) => run = next,
                            None => return effects,
                        }
                        changed = true;
                        continue;
                    }
                }
                CheckPhase::CleanupRestoreSettle => {
                    self.camera_check_tick_cleanup_restore_settle(&mut run, now, &mut effects)
                }
                CheckPhase::TrackingStopWait
                | CheckPhase::PreviewStopTrackingWait
                | CheckPhase::GimbalCenterWait
                | CheckPhase::GimbalStopWait
                | CheckPhase::RestoreMoveWait
                | CheckPhase::FinalStopWait
                | CheckPhase::TrackingRestoreWait
                | CheckPhase::CleanupRestoreWait
                | CheckPhase::CleanupStopWait => break,
                CheckPhase::Done => return effects,
            }
            if run.awaiting.is_some() || run.phase == CheckPhase::Done {
                break;
            }
            if run.phase == before && !changed {
                break;
            }
            changed = false;
        }
        if run.phase == CheckPhase::Done {
            return effects;
        }
        self.camera_check = Some(run);
        effects
    }

    pub(crate) fn camera_check_abort_disconnected(&mut self) {
        let Some(mut run) = self.camera_check.take() else {
            return;
        };
        let now = self.clock_ms;
        run.awaiting = None;
        let mut marked = false;
        for (index, row) in run.rows.iter_mut().enumerate() {
            if row.status == CheckStatus::Running {
                row.status = CheckStatus::Fail;
                row.detail = format!("daemon disconnected during check ({})", row.detail);
                row.duration_ms = now.saturating_sub(run.row_started[index]);
                marked = true;
                break;
            }
        }
        for (index, row) in run.rows.iter_mut().enumerate() {
            if matches!(row.status, CheckStatus::Pending | CheckStatus::Running) {
                row.status = CheckStatus::Skip;
                row.detail = "daemon disconnected".into();
                row.duration_ms = now.saturating_sub(run.row_started[index]);
            }
        }
        if !marked {
            run.rows[CLEANUP_ROW].status = CheckStatus::Fail;
            run.rows[CLEANUP_ROW].detail = "daemon disconnected during camera check".into();
        } else {
            run.rows[CLEANUP_ROW].status = CheckStatus::Skip;
            run.rows[CLEANUP_ROW].detail = "cleanup skipped: daemon disconnected".into();
        }
        run.rows[CLEANUP_ROW].duration_ms = now.saturating_sub(run.row_started[CLEANUP_ROW]);
        run.cancelled = true;
        let mut effects = Vec::new();
        self.camera_check_finish(run, now, &mut effects);
        self.pending_effects.extend(effects);
    }

    pub fn cancel_camera_check(&mut self, now: u64) -> Vec<Effect> {
        let Some(run) = self.camera_check.take() else {
            return self.fail_local("no camera check is running".into());
        };
        self.clock_ms = now;
        let mut effects = vec![Effect::Redraw];
        let mut run = run;
        run.cancelled = true;
        run.awaiting = None;
        run.step_started_ms = now;
        run.cleanup_reason = Some("cancelled".into());
        for (index, row) in run.rows.iter_mut().enumerate() {
            if index == CLEANUP_ROW {
                continue;
            }
            if matches!(row.status, CheckStatus::Pending | CheckStatus::Running) {
                row.status = CheckStatus::Skip;
                row.detail = if row.detail.trim().is_empty() {
                    "cancelled".into()
                } else {
                    format!("cancelled ({})", row.detail)
                };
                row.duration_ms = now.saturating_sub(run.row_started[index]);
            }
        }
        run.rows[CLEANUP_ROW].status = CheckStatus::Running;
        run.rows[CLEANUP_ROW].detail = "Cleaning up after cancel".into();
        run.rows[CLEANUP_ROW].duration_ms = 0;
        run.row_started[CLEANUP_ROW] = now;
        self.record_event(format!("camera check #{} cancelled", run.check_id));
        if run.preview_used && self.preview.is_active() {
            self.camera_check_request_preview_stop(&mut run, now, &mut effects, true);
            self.camera_check = Some(run);
            return effects;
        }
        if let Some(next) = self.camera_check_cleanup_gimbal(run, now, &mut effects) {
            self.camera_check = Some(next);
        }
        effects
    }

    pub fn camera_check_command_finished(
        &mut self,
        command: &UiCommand,
        result: Result<(), String>,
        now: u64,
    ) -> bool {
        let Some(run) = self.camera_check.take() else {
            return false;
        };
        if run.awaiting.as_ref() != Some(command) {
            self.camera_check = Some(run);
            return false;
        }
        self.clock_ms = now;
        let mut effects = self.pending_effects.split_off(0);
        let (next, added) =
            self.camera_check_command_result(run, command, result, now, &mut effects);
        self.pending_effects.extend(added);
        if let Some(run) = next {
            self.camera_check = Some(run);
        }
        true
    }
}
