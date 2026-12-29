use super::*;
use crate::model::{Effect, State, UiCommand};
use obsbot_proto::values::number;
use serde_json::json;
impl State {
    pub(super) fn camera_check_command_result(
        &mut self,
        mut run: CameraCheckRun,
        command: &UiCommand,
        result: Result<(), String>,
        now: u64,
        effects: &mut Vec<Effect>,
    ) -> (Option<CameraCheckRun>, Vec<Effect>) {
        run.awaiting = None;
        let before = effects.len();
        match (run.phase, command) {
            (CheckPhase::PreviewStopTrackingWait, UiCommand::Set { path, .. })
                if path == "tracking.mode" =>
            {
                if let Err(error) = result {
                    self.record_event(format!(
                        "camera check #{} could not pause tracking before stopping preview: {error}",
                        run.check_id
                    ));
                }
                if run.stop_preview_cleanup {
                    run.phase = CheckPhase::CleanupPreviewWait;
                } else {
                    run.phase = CheckPhase::PreviewStopWait;
                }
                run.step_started_ms = now;
                effects.push(Effect::PreviewStop);
                effects.push(Effect::Redraw);
            }
            (CheckPhase::TrackingStopWait, UiCommand::Set { path, .. })
                if path == "tracking.mode" =>
            {
                match result {
                    Ok(()) => {
                        run = self.camera_check_send_center(run, now, effects);
                    }
                    Err(error) => {
                        run.rows[CENTER_ROW].status = CheckStatus::Fail;
                        run.rows[CENTER_ROW].detail = format!("could not pause tracking: {error}");
                        run.rows[CENTER_ROW].duration_ms =
                            now.saturating_sub(run.row_started[CENTER_ROW]);
                        self.camera_check_start_cleanup(
                            &mut run,
                            now,
                            effects,
                            "aborted after tracking pause failure",
                        );
                        if run.phase == CheckPhase::Done {
                            return (None, effects[before..].to_vec());
                        }
                    }
                }
            }
            (CheckPhase::GimbalCenterWait, UiCommand::Act { action, .. })
                if action == "gimbal.move" =>
            {
                match result {
                    Ok(()) => {
                        run.rows[CENTER_ROW].detail =
                            "Center command acknowledged; waiting for pose".into();
                        run.phase = CheckPhase::GimbalCenterSettle;
                        run.step_started_ms = now;
                    }
                    Err(error) => {
                        run.rows[CENTER_ROW].status = CheckStatus::Fail;
                        run.rows[CENTER_ROW].detail = format!("center move failed: {error}");
                        run.rows[CENTER_ROW].duration_ms =
                            now.saturating_sub(run.row_started[CENTER_ROW]);
                        self.camera_check_start_cleanup(
                            &mut run,
                            now,
                            effects,
                            "aborted after center command failure",
                        );
                        if run.phase == CheckPhase::Done {
                            return (None, effects[before..].to_vec());
                        }
                    }
                }
            }
            (CheckPhase::GimbalStopWait, UiCommand::Act { action, .. })
                if action == "gimbal.stop" =>
            {
                match result {
                    Ok(()) => {
                        run.rows[STOP_ROW].status = CheckStatus::Pass;
                        run.rows[STOP_ROW].detail = "gimbal.stop acknowledged".into();
                        run.rows[STOP_ROW].duration_ms =
                            now.saturating_sub(run.row_started[STOP_ROW]);
                        if let Some(saved) = run.started_pose.clone() {
                            if self.pose_near(&saved, POSE_TOLERANCE) {
                                run.rows[RESTORE_ROW].status = CheckStatus::Pass;
                                run.rows[RESTORE_ROW].detail = "already at starting pose".into();
                                run.rows[RESTORE_ROW].duration_ms =
                                    now.saturating_sub(run.row_started[RESTORE_ROW]);
                                self.camera_check_send_final_stop(
                                    &mut run,
                                    now,
                                    effects,
                                    "Verifying final gimbal stop",
                                );
                            } else {
                                run.rows[RESTORE_ROW].status = CheckStatus::Running;
                                run.rows[RESTORE_ROW].detail = format!(
                                    "Moving back to pan {:.1} tilt {:.1}",
                                    saved.pan, saved.tilt
                                );
                                run.row_started[RESTORE_ROW] = now;
                                run.phase = CheckPhase::RestoreMoveWait;
                                let cmd = UiCommand::Act {
                                    action: "gimbal.move".into(),
                                    params: json!({"pan": number(f64::from(saved.pan)), "tilt": number(f64::from(saved.tilt))}),
                                };
                                run.awaiting = Some(cmd.clone());
                                run.step_started_ms = now;
                                effects.push(Effect::Command(cmd));
                            }
                        } else {
                            run.rows[RESTORE_ROW].status = CheckStatus::Skip;
                            run.rows[RESTORE_ROW].detail = "starting pose unknown".into();
                            self.camera_check_send_final_stop(
                                &mut run,
                                now,
                                effects,
                                "Verifying final gimbal stop",
                            );
                        }
                    }
                    Err(error) => {
                        run.rows[STOP_ROW].status = CheckStatus::Fail;
                        run.rows[STOP_ROW].detail = format!("gimbal.stop failed: {error}");
                        run.rows[STOP_ROW].duration_ms =
                            now.saturating_sub(run.row_started[STOP_ROW]);
                        self.camera_check_start_cleanup(
                            &mut run,
                            now,
                            effects,
                            "aborted after gimbal stop failure",
                        );
                        if run.phase == CheckPhase::Done {
                            return (None, effects[before..].to_vec());
                        }
                    }
                }
            }
            (CheckPhase::RestoreMoveWait, UiCommand::Act { action, .. })
                if action == "gimbal.move" =>
            {
                match result {
                    Ok(()) => {
                        run.rows[RESTORE_ROW].detail =
                            "Restore command acknowledged; waiting for pose".into();
                        run.phase = CheckPhase::RestoreSettle;
                        run.step_started_ms = now;
                    }
                    Err(error) => {
                        run.rows[RESTORE_ROW].status = CheckStatus::Fail;
                        run.rows[RESTORE_ROW].detail = format!("restore failed: {error}");
                        run.rows[RESTORE_ROW].duration_ms =
                            now.saturating_sub(run.row_started[RESTORE_ROW]);
                        self.camera_check_send_final_stop(
                            &mut run,
                            now,
                            effects,
                            "Stopping gimbal after restore failure",
                        );
                    }
                }
            }
            (CheckPhase::FinalStopWait, UiCommand::Act { action, .. })
                if action == "gimbal.stop" =>
            {
                match result {
                    Ok(()) => {
                        run.rows[CLEANUP_ROW].status =
                            if run.rows[CLEANUP_ROW].status == CheckStatus::Running {
                                CheckStatus::Pass
                            } else {
                                run.rows[CLEANUP_ROW].status
                            };
                        run.rows[CLEANUP_ROW].detail = format!(
                            "{} · final gimbal stop acknowledged",
                            run.rows[CLEANUP_ROW].detail
                        );
                    }
                    Err(error) => {
                        run.rows[CLEANUP_ROW].status = CheckStatus::Warn;
                        run.rows[CLEANUP_ROW].detail = format!("final gimbal stop failed: {error}");
                    }
                }
                run.rows[CLEANUP_ROW].duration_ms =
                    now.saturating_sub(run.row_started[CLEANUP_ROW]);
                if let Some(mode) = run.saved_tracking_mode.clone()
                    && run.tracking_touched
                    && self.can_write_tracking_mode()
                {
                    run.rows[CLEANUP_ROW].detail = format!(
                        "{} · restoring tracking mode {mode}",
                        run.rows[CLEANUP_ROW].detail
                    );
                    run.phase = CheckPhase::TrackingRestoreWait;
                    let cmd = UiCommand::Set {
                        path: "tracking.mode".into(),
                        value: json!(mode),
                    };
                    run.awaiting = Some(cmd.clone());
                    run.step_started_ms = now;
                    effects.push(Effect::Command(cmd));
                } else {
                    self.camera_check_finish(run, now, effects);
                    return (None, effects[before..].to_vec());
                }
            }
            (CheckPhase::TrackingRestoreWait, UiCommand::Set { path, .. })
                if path == "tracking.mode" =>
            {
                match result {
                    Ok(()) => {
                        run.tracking_restored = Some(true);
                        run.rows[CLEANUP_ROW].detail =
                            format!("{} · tracking mode restored", run.rows[CLEANUP_ROW].detail);
                    }
                    Err(error) => {
                        run.tracking_restored = Some(false);
                        run.rows[CLEANUP_ROW].status = CheckStatus::Warn;
                        run.rows[CLEANUP_ROW].detail = format!(
                            "{} · tracking restore failed: {error}",
                            run.rows[CLEANUP_ROW].detail
                        );
                    }
                }
                run.rows[CLEANUP_ROW].duration_ms =
                    now.saturating_sub(run.row_started[CLEANUP_ROW]);
                self.camera_check_finish(run, now, effects);
                return (None, effects[before..].to_vec());
            }
            (CheckPhase::CleanupRestoreWait, UiCommand::Act { action, .. })
                if action == "gimbal.move" =>
            {
                match result {
                    Ok(()) => {
                        run.rows[RESTORE_ROW].status = CheckStatus::Running;
                        run.rows[RESTORE_ROW].detail =
                            "Restore command acknowledged; waiting for pose".into();
                        run.phase = CheckPhase::CleanupRestoreSettle;
                        run.step_started_ms = now;
                    }
                    Err(error) => {
                        run.rows[RESTORE_ROW].status = CheckStatus::Fail;
                        run.rows[RESTORE_ROW].detail = format!("restore failed: {error}");
                        run.rows[RESTORE_ROW].duration_ms =
                            now.saturating_sub(run.row_started[RESTORE_ROW]);
                        self.camera_check_send_cleanup_stop(&mut run, now, effects);
                    }
                }
            }
            (CheckPhase::CleanupStopWait, UiCommand::Act { action, .. })
                if action == "gimbal.stop" =>
            {
                match result {
                    Ok(()) => {
                        if run.rows[CLEANUP_ROW].status == CheckStatus::Running {
                            run.rows[CLEANUP_ROW].status = if run.cancelled
                                || run.rows.iter().any(|row| row.status == CheckStatus::Fail)
                            {
                                CheckStatus::Warn
                            } else {
                                CheckStatus::Pass
                            };
                        }
                        run.rows[CLEANUP_ROW].detail = format!(
                            "{} · gimbal.stop acknowledged",
                            run.rows[CLEANUP_ROW].detail
                        );
                    }
                    Err(error) => {
                        run.rows[CLEANUP_ROW].status = CheckStatus::Warn;
                        run.rows[CLEANUP_ROW].detail =
                            format!("gimbal.stop failed during cleanup: {error}");
                    }
                }
                run.rows[CLEANUP_ROW].duration_ms =
                    now.saturating_sub(run.row_started[CLEANUP_ROW]);
                run.gimbal_touched = false;
                match self.camera_check_after_cleanup(run, now, effects) {
                    Some(next) => return (Some(next), effects[before..].to_vec()),
                    None => return (None, effects[before..].to_vec()),
                }
            }
            _ => {
                self.camera_check_finish(run, now, effects);
                return (None, effects[before..].to_vec());
            }
        }
        (Some(run), effects[before..].to_vec())
    }
}
