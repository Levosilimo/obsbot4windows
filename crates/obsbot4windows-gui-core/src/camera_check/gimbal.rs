use super::*;
use crate::model::{Effect, State, UiCommand};
use obsbot_proto::values::number;
use serde_json::json;
impl State {
    pub(super) fn camera_check_begin_gimbal(
        &mut self,
        mut run: CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) -> Option<CameraCheckRun> {
        let has_gimbal =
            self.actions.contains_key("gimbal.move") && self.actions.contains_key("gimbal.stop");
        let Some(saved) = run.started_pose.clone() else {
            self.camera_check_skip_gimbal(&mut run, "starting gimbal pose unavailable");
            return self.camera_check_cleanup_after_gimbal(run, now, effects);
        };
        if !has_gimbal {
            self.camera_check_skip_gimbal(
                &mut run,
                "camera does not expose gimbal.move/gimbal.stop",
            );
            return self.camera_check_cleanup_after_gimbal(run, now, effects);
        }
        if let Some(mode) = run.saved_tracking_mode.clone()
            && self.current_tracking_mode().as_deref() != Some("static")
            && self.can_write_tracking_mode()
        {
            run.tracking_touched = true;
            run.rows[CENTER_ROW].status = CheckStatus::Running;
            run.rows[CENTER_ROW].detail =
                format!("Pausing tracking mode {mode} before moving gimbal");
            run.row_started[CENTER_ROW] = now;
            run.phase = CheckPhase::TrackingStopWait;
            let command = UiCommand::Set {
                path: "tracking.mode".into(),
                value: json!("static"),
            };
            run.awaiting = Some(command.clone());
            run.step_started_ms = now;
            effects.push(Effect::Command(command));
            effects.push(Effect::Redraw);
            return Some(run);
        }
        run.gimbal_touched = true;
        run.rows[CENTER_ROW].status = CheckStatus::Running;
        run.rows[CENTER_ROW].detail = "Moving gimbal to center".into();
        run.row_started[CENTER_ROW] = now;
        run.phase = CheckPhase::GimbalCenterWait;
        let command = UiCommand::Act {
            action: "gimbal.move".into(),
            params: json!({"pan": 0, "tilt": 0}),
        };
        run.awaiting = Some(command.clone());
        run.step_started_ms = now;
        effects.push(Effect::Command(command));
        effects.push(Effect::Redraw);
        self.record_event(format!(
            "camera check #{} moving gimbal to center from pan {:.1} tilt {:.1}",
            run.check_id, saved.pan, saved.tilt
        ));
        Some(run)
    }

    pub(super) fn camera_check_skip_gimbal(&self, run: &mut CameraCheckRun, reason: &str) {
        for index in [CENTER_ROW, STOP_ROW, RESTORE_ROW] {
            let row = &mut run.rows[index];
            if matches!(row.status, CheckStatus::Pending | CheckStatus::Running) {
                row.status = CheckStatus::Skip;
                row.detail = reason.into();
                row.duration_ms = 0;
            }
        }
    }

    pub(super) fn camera_check_send_center(
        &mut self,
        mut run: CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) -> CameraCheckRun {
        run.gimbal_touched = true;
        run.rows[CENTER_ROW].status = CheckStatus::Running;
        run.rows[CENTER_ROW].detail = "Moving gimbal to center".into();
        run.row_started[CENTER_ROW] = now;
        run.phase = CheckPhase::GimbalCenterWait;
        let command = UiCommand::Act {
            action: "gimbal.move".into(),
            params: json!({"pan": 0, "tilt": 0}),
        };
        run.awaiting = Some(command.clone());
        run.step_started_ms = now;
        effects.push(Effect::Command(command));
        effects.push(Effect::Redraw);
        run
    }

    pub(super) fn camera_check_tick_center_settle(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) {
        let center = PoseReport {
            pan: 0.0,
            tilt: 0.0,
        };
        if self.pose_near(&center, POSE_TOLERANCE) {
            run.rows[CENTER_ROW].status = CheckStatus::Pass;
            run.rows[CENTER_ROW].detail = format!(
                "centered at pan {:.1} tilt {:.1}",
                self.pan.unwrap_or(0.0),
                self.tilt.unwrap_or(0.0)
            );
            run.rows[CENTER_ROW].duration_ms = now.saturating_sub(run.row_started[CENTER_ROW]);
            run.rows[STOP_ROW].status = CheckStatus::Running;
            run.rows[STOP_ROW].detail = "Sending gimbal.stop".into();
            run.row_started[STOP_ROW] = now;
            run.phase = CheckPhase::GimbalStopWait;
            let command = UiCommand::Act {
                action: "gimbal.stop".into(),
                params: json!({}),
            };
            run.awaiting = Some(command.clone());
            run.step_started_ms = now;
            effects.push(Effect::Command(command));
            effects.push(Effect::Redraw);
            return;
        }
        if now.saturating_sub(run.step_started_ms) >= GIMBAL_TIMEOUT_MS {
            let detail = format!(
                "pose did not settle at center within {GIMBAL_TIMEOUT_MS} ms (pan {} tilt {})",
                self.pan
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_else(|| "?".into()),
                self.tilt
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_else(|| "?".into())
            );
            run.rows[CENTER_ROW].status = CheckStatus::Fail;
            run.rows[CENTER_ROW].detail = detail;
            run.rows[CENTER_ROW].duration_ms = now.saturating_sub(run.row_started[CENTER_ROW]);
            run.cleanup_reason = Some("center settle timeout".into());
            self.camera_check_start_cleanup(run, now, effects, "aborted after center timeout");
        }
    }

    pub(super) fn camera_check_tick_restore_settle(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) {
        let Some(saved) = run.started_pose.clone() else {
            return;
        };
        if self.pose_near(&saved, POSE_TOLERANCE) {
            run.rows[RESTORE_ROW].status = CheckStatus::Pass;
            run.rows[RESTORE_ROW].detail = format!(
                "restored to pan {:.1} tilt {:.1}",
                self.pan.unwrap_or(saved.pan),
                self.tilt.unwrap_or(saved.tilt)
            );
            run.rows[RESTORE_ROW].duration_ms = now.saturating_sub(run.row_started[RESTORE_ROW]);
            self.camera_check_send_final_stop(run, now, effects, "Verifying final gimbal stop");
            return;
        }
        if now.saturating_sub(run.step_started_ms) >= GIMBAL_TIMEOUT_MS {
            run.rows[RESTORE_ROW].status = CheckStatus::Warn;
            run.rows[RESTORE_ROW].detail = format!(
                "starting pose not confirmed within {GIMBAL_TIMEOUT_MS} ms; final pan {} tilt {}",
                self.pan
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_else(|| "?".into()),
                self.tilt
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_else(|| "?".into())
            );
            run.rows[RESTORE_ROW].duration_ms = now.saturating_sub(run.row_started[RESTORE_ROW]);
            self.camera_check_send_final_stop(
                run,
                now,
                effects,
                "Stopping gimbal after restore timeout",
            );
        }
    }

    pub(super) fn camera_check_send_final_stop(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
        detail: &str,
    ) {
        run.rows[CLEANUP_ROW].status = CheckStatus::Running;
        run.rows[CLEANUP_ROW].detail = detail.into();
        if run.row_started[CLEANUP_ROW] == 0 {
            run.row_started[CLEANUP_ROW] = now;
        }
        run.phase = CheckPhase::FinalStopWait;
        let command = UiCommand::Act {
            action: "gimbal.stop".into(),
            params: json!({}),
        };
        run.awaiting = Some(command.clone());
        run.step_started_ms = now;
        effects.push(Effect::Command(command));
        effects.push(Effect::Redraw);
    }

    pub(super) fn camera_check_tick_cleanup_restore_settle(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) {
        let Some(saved) = run.started_pose.clone() else {
            self.camera_check_send_cleanup_stop(run, now, effects);
            return;
        };
        if self.pose_near(&saved, POSE_TOLERANCE) {
            run.rows[RESTORE_ROW].status = CheckStatus::Pass;
            run.rows[RESTORE_ROW].detail = format!(
                "restored to pan {:.1} tilt {:.1}",
                self.pan.unwrap_or(saved.pan),
                self.tilt.unwrap_or(saved.tilt)
            );
            run.rows[RESTORE_ROW].duration_ms = now.saturating_sub(run.row_started[RESTORE_ROW]);
            self.camera_check_send_cleanup_stop(run, now, effects);
            return;
        }
        if now.saturating_sub(run.step_started_ms) >= GIMBAL_TIMEOUT_MS {
            run.rows[RESTORE_ROW].status = CheckStatus::Warn;
            run.rows[RESTORE_ROW].detail = format!(
                "restore not confirmed within {GIMBAL_TIMEOUT_MS} ms; final pan {} tilt {}",
                self.pan
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_else(|| "?".into()),
                self.tilt
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_else(|| "?".into())
            );
            run.rows[RESTORE_ROW].duration_ms = now.saturating_sub(run.row_started[RESTORE_ROW]);
            self.camera_check_send_cleanup_stop(run, now, effects);
        }
    }

    pub(super) fn camera_check_send_cleanup_stop(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) {
        if self.actions.contains_key("gimbal.stop") {
            run.rows[CLEANUP_ROW].status = CheckStatus::Running;
            run.rows[CLEANUP_ROW].detail = "Stopping gimbal during cleanup".into();
            run.phase = CheckPhase::CleanupStopWait;
            let command = UiCommand::Act {
                action: "gimbal.stop".into(),
                params: json!({}),
            };
            run.awaiting = Some(command.clone());
            run.step_started_ms = now;
            effects.push(Effect::Command(command));
            effects.push(Effect::Redraw);
        } else {
            let mut taken = run.clone();
            taken.awaiting = None;
            run.phase = CheckPhase::Done;
            if let Some(next) = self.camera_check_after_cleanup(taken, now, effects) {
                *run = next;
            }
        }
    }

    pub(super) fn camera_check_request_preview_stop(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
        cleanup: bool,
    ) {
        let current = self.current_tracking_mode();
        if current.as_deref() != Some("static") && self.can_write_tracking_mode() {
            run.tracking_touched = true;
            run.stop_preview_cleanup = cleanup;
            run.phase = CheckPhase::PreviewStopTrackingWait;
            let command = UiCommand::Set {
                path: "tracking.mode".into(),
                value: json!("static"),
            };
            run.awaiting = Some(command.clone());
            run.step_started_ms = now;
            effects.push(Effect::Command(command));
            effects.push(Effect::Redraw);
            return;
        }
        run.phase = if cleanup {
            CheckPhase::CleanupPreviewWait
        } else {
            CheckPhase::PreviewStopWait
        };
        run.step_started_ms = now;
        effects.push(Effect::PreviewStop);
        effects.push(Effect::Redraw);
    }

    pub(super) fn camera_check_start_cleanup(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
        reason: &str,
    ) {
        for index in [
            DEVICE_ROW,
            AWAKE_ROW,
            IDENTITY_ROW,
            USB_ROW,
            PREVIEW_ROW,
            FPS_ROW,
            CENTER_ROW,
            STOP_ROW,
            RESTORE_ROW,
        ] {
            let row = &mut run.rows[index];
            if matches!(row.status, CheckStatus::Pending | CheckStatus::Running) {
                row.status = CheckStatus::Skip;
                row.detail = reason.into();
                row.duration_ms = now.saturating_sub(run.row_started[index]);
            }
        }
        if run.rows[CLEANUP_ROW].status != CheckStatus::Running {
            run.rows[CLEANUP_ROW].status = CheckStatus::Running;
            run.rows[CLEANUP_ROW].detail = "Cleaning up after failure".into();
            run.row_started[CLEANUP_ROW] = now;
        }
        run.awaiting = None;
        run.step_started_ms = now;
        if run.preview_used && self.preview.is_active() {
            self.camera_check_request_preview_stop(run, now, effects, true);
            effects.push(Effect::Redraw);
            return;
        }
        let mut taken = run.clone();
        taken.awaiting = None;
        run.phase = CheckPhase::Done;
        if let Some(next) = self.camera_check_cleanup_gimbal(taken, now, effects) {
            *run = next;
        }
    }

    pub(super) fn camera_check_cleanup_gimbal(
        &mut self,
        mut run: CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) -> Option<CameraCheckRun> {
        if run.rows[CLEANUP_ROW].status != CheckStatus::Running {
            run.rows[CLEANUP_ROW].status = CheckStatus::Running;
            run.rows[CLEANUP_ROW].detail = "Cleaning up".into();
            run.row_started[CLEANUP_ROW] = now;
        }
        if (run.gimbal_touched || run.tracking_touched) && self.actions.contains_key("gimbal.stop")
        {
            let saved = run.started_pose.clone();
            if let Some(saved) = saved
                && self.actions.contains_key("gimbal.move")
                && !self.pose_near(&saved, POSE_TOLERANCE)
            {
                run.rows[RESTORE_ROW].status = CheckStatus::Running;
                run.rows[RESTORE_ROW].detail = "Restoring starting pose".into();
                run.row_started[RESTORE_ROW] = now;
                run.phase = CheckPhase::CleanupRestoreWait;
                let command = UiCommand::Act {
                    action: "gimbal.move".into(),
                    params: json!({"pan": number(f64::from(saved.pan)), "tilt": number(f64::from(saved.tilt))}),
                };
                run.awaiting = Some(command.clone());
                run.step_started_ms = now;
                effects.push(Effect::Command(command));
                effects.push(Effect::Redraw);
                return Some(run);
            }
            if run.rows[RESTORE_ROW].status == CheckStatus::Pending {
                run.rows[RESTORE_ROW].status = CheckStatus::Skip;
                run.rows[RESTORE_ROW].detail = "already at starting pose".into();
            }
            self.camera_check_send_cleanup_stop(&mut run, now, effects);
            return Some(run);
        }
        run.rows[CLEANUP_ROW].status =
            if run.cancelled || run.rows.iter().any(|row| row.status == CheckStatus::Fail) {
                CheckStatus::Warn
            } else {
                CheckStatus::Pass
            };
        run.rows[CLEANUP_ROW].detail = "Preview stopped; no gimbal action needed".into();
        run.rows[CLEANUP_ROW].duration_ms = now.saturating_sub(run.row_started[CLEANUP_ROW]);
        self.camera_check_after_cleanup(run, now, effects)
    }

    pub(super) fn camera_check_after_cleanup(
        &mut self,
        mut run: CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) -> Option<CameraCheckRun> {
        let mode = run.saved_tracking_mode.clone();
        if run.tracking_touched
            && let Some(mode) = mode
            && self.can_write_tracking_mode()
        {
            run.rows[CLEANUP_ROW].status = if run.rows[CLEANUP_ROW].status == CheckStatus::Pass {
                CheckStatus::Running
            } else {
                run.rows[CLEANUP_ROW].status
            };
            run.rows[CLEANUP_ROW].detail = format!(
                "{} · restoring tracking mode {mode}",
                run.rows[CLEANUP_ROW].detail
            );
            run.phase = CheckPhase::TrackingRestoreWait;
            let command = UiCommand::Set {
                path: "tracking.mode".into(),
                value: json!(mode),
            };
            run.awaiting = Some(command.clone());
            run.step_started_ms = now;
            effects.push(Effect::Command(command));
            effects.push(Effect::Redraw);
            return Some(run);
        }
        self.camera_check_finish(run, now, effects);
        None
    }

    pub(super) fn camera_check_cleanup_after_gimbal(
        &mut self,
        mut run: CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) -> Option<CameraCheckRun> {
        run.rows[CLEANUP_ROW].status = if run.preview_used {
            CheckStatus::Pass
        } else {
            CheckStatus::Skip
        };
        run.rows[CLEANUP_ROW].detail = if run.preview_used {
            "Preview stopped; gimbal checks skipped".into()
        } else {
            "preview and gimbal checks skipped".into()
        };
        run.rows[CLEANUP_ROW].duration_ms = 0;
        self.camera_check_finish(run, now, effects);
        None
    }
}
