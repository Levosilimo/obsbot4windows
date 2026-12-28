use super::*;
use crate::model::{Effect, State};
use crate::preview::PreviewState;
use serde_json::Value;
impl State {
    pub(super) fn camera_check_evaluate_initial(&mut self, run: &mut CameraCheckRun, now: u64) {
        let model = self.device.as_ref().map(|d| d.model.clone());
        if self.connection != crate::model::ConnectionState::Connected
            || self.device_id.is_none()
            || !self.available
            || self.description.is_none()
        {
            run.rows[DEVICE_ROW].status = CheckStatus::Fail;
            run.rows[DEVICE_ROW].detail = "camera unavailable or daemon not connected".into();
            run.rows[AWAKE_ROW].status = CheckStatus::Skip;
            run.rows[AWAKE_ROW].detail = "device unavailable".into();
            run.rows[IDENTITY_ROW].status = CheckStatus::Skip;
            run.rows[IDENTITY_ROW].detail = "device unavailable".into();
            run.rows[USB_ROW].status = CheckStatus::Skip;
            run.rows[USB_ROW].detail = "device unavailable".into();
            for row in run.rows.iter_mut().take(RESTORE_ROW + 1).skip(PREVIEW_ROW) {
                row.status = CheckStatus::Skip;
                row.detail = "device unavailable".into();
            }
            return;
        }
        run.rows[DEVICE_ROW].status = CheckStatus::Pass;
        run.rows[DEVICE_ROW].detail = format!("{} available", model.as_deref().unwrap_or("camera"));
        run.rows[DEVICE_ROW].duration_ms = now.saturating_sub(run.row_started[DEVICE_ROW]);

        run.rows[AWAKE_ROW].status = if self.asleep {
            CheckStatus::Warn
        } else {
            CheckStatus::Pass
        };
        run.rows[AWAKE_ROW].detail = if self.asleep {
            "camera started asleep; use Wake before changing settings".into()
        } else {
            "camera awake".into()
        };
        run.rows[AWAKE_ROW].duration_ms = now.saturating_sub(run.row_started[AWAKE_ROW]);

        let device = self.device.as_ref();
        let firmware = device.and_then(|d| d.firmware.clone()).unwrap_or_default();
        let identity = match (device, self.raw_state.is_some()) {
            (Some(d), true) => format!(
                "{} · {} · firmware {}",
                d.name,
                d.model,
                if firmware.is_empty() { "?" } else { &firmware }
            ),
            _ => "identity or state missing".into(),
        };
        run.rows[IDENTITY_ROW].status =
            if self.raw_state.is_some() && self.unread.is_empty() && self.pending.is_empty() {
                CheckStatus::Pass
            } else if self.raw_state.is_some() {
                CheckStatus::Warn
            } else {
                CheckStatus::Fail
            };
        run.rows[IDENTITY_ROW].detail = format!(
            "{identity} · rev {} · unread {} · pending {}",
            self.rev.unwrap_or(0),
            self.unread.len(),
            self.pending.len()
        );
        run.rows[IDENTITY_ROW].duration_ms = now.saturating_sub(run.row_started[IDENTITY_ROW]);

        let usb = device.map(|d| &d.usb);
        run.rows[USB_ROW].status = match usb {
            Some(usb) if !usb.vendor.is_empty() && !usb.product.is_empty() => CheckStatus::Pass,
            Some(_) => CheckStatus::Warn,
            None => CheckStatus::Skip,
        };
        run.rows[USB_ROW].detail = match usb {
            Some(usb) => format!(
                "usb {}:{} · interfaces {} · bcdDevice {}",
                usb.vendor,
                usb.product,
                usb.interfaces.len(),
                usb.bcd_device
            ),
            None => "usb facts unavailable".into(),
        };
        run.rows[USB_ROW].duration_ms = now.saturating_sub(run.row_started[USB_ROW]);
    }

    pub(super) fn camera_check_after_initial(
        &mut self,
        mut run: CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) -> Option<CameraCheckRun> {
        if run.rows[DEVICE_ROW].status == CheckStatus::Fail {
            run.rows[CLEANUP_ROW].status = CheckStatus::Skip;
            run.rows[CLEANUP_ROW].detail = "no device to clean up".into();
            self.camera_check_finish(run, now, effects);
            return None;
        }
        if !self.preview.available {
            self.camera_check_skip_preview(&mut run, "preview is unavailable");
            return self.camera_check_begin_gimbal(run, now, effects);
        }
        if !self.on_air_apps.is_empty() {
            let apps = self.on_air_apps.join(", ");
            self.camera_check_skip_preview(
                &mut run,
                &format!("another app is streaming the camera: {apps}"),
            );
            run.rows[PREVIEW_ROW].status = CheckStatus::Warn;
            return self.camera_check_begin_gimbal(run, now, effects);
        }
        run.preview_used = true;
        run.rows[PREVIEW_ROW].status = CheckStatus::Running;
        run.rows[PREVIEW_ROW].detail = "Starting preview and waiting for the first frame".into();
        run.row_started[PREVIEW_ROW] = now;
        run.step_started_ms = now;
        run.phase = CheckPhase::PreviewWait;
        effects.push(Effect::PreviewStart { confirmed: false });
        Some(run)
    }

    pub(super) fn camera_check_skip_preview(&self, run: &mut CameraCheckRun, reason: &str) {
        for index in [PREVIEW_ROW, FPS_ROW] {
            let row = &mut run.rows[index];
            if matches!(row.status, CheckStatus::Pending | CheckStatus::Running) {
                row.status = CheckStatus::Skip;
                row.detail = reason.into();
                row.duration_ms = 0;
            }
        }
    }

    pub(super) fn camera_check_tick_preview_wait(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) {
        match self.preview.state {
            PreviewState::Running if self.preview.frames > 0 => {
                let first = self
                    .preview
                    .first_frame_ms
                    .unwrap_or_else(|| now.saturating_sub(run.step_started_ms));
                let on_air = if self.on_air {
                    "on air"
                } else {
                    "no external on-air holder"
                };
                let format = self.preview.format_line();
                run.rows[PREVIEW_ROW].status = CheckStatus::Pass;
                run.rows[PREVIEW_ROW].detail =
                    format!("{format} · first frame {first} ms · {on_air}");
                run.rows[PREVIEW_ROW].duration_ms =
                    now.saturating_sub(run.row_started[PREVIEW_ROW]);
                run.preview_first_frame_at_ms = Some(now);
                run.rows[FPS_ROW].status = CheckStatus::Running;
                run.rows[FPS_ROW].detail = "Measuring preview delivery for 1 s".into();
                run.row_started[FPS_ROW] = now;
                run.step_started_ms = now;
                run.phase = CheckPhase::PreviewMeasure;
            }
            PreviewState::Error => {
                let msg = self
                    .preview
                    .message
                    .clone()
                    .unwrap_or_else(|| "preview failed".into());
                run.rows[PREVIEW_ROW].status = CheckStatus::Fail;
                run.rows[PREVIEW_ROW].detail = msg;
                run.rows[PREVIEW_ROW].duration_ms =
                    now.saturating_sub(run.row_started[PREVIEW_ROW]);
                run.rows[FPS_ROW].status = CheckStatus::Skip;
                run.rows[FPS_ROW].detail = "preview did not start".into();
                run.rows[CLEANUP_ROW].status = CheckStatus::Running;
                run.rows[CLEANUP_ROW].detail = "Stopping failed preview".into();
                run.phase = CheckPhase::PreviewStopWait;
                run.step_started_ms = now;
                effects.push(Effect::PreviewStop);
            }
            PreviewState::Conflict | PreviewState::Asleep | PreviewState::Unavailable => {
                let msg = self
                    .preview
                    .message
                    .clone()
                    .unwrap_or_else(|| "preview is blocked".into());
                self.camera_check_skip_preview(run, &msg);
                run.preview_used = false;
                run.phase = CheckPhase::PreviewStopWait;
                run.step_started_ms = now;
            }
            _ => {
                let timeout = self.preview.first_frame_timeout_ms.clamp(1_000, 15_000);
                if now.saturating_sub(run.step_started_ms) >= timeout {
                    run.rows[PREVIEW_ROW].status = CheckStatus::Fail;
                    run.rows[PREVIEW_ROW].detail =
                        format!("first frame timed out after {timeout} ms");
                    run.rows[PREVIEW_ROW].duration_ms =
                        now.saturating_sub(run.row_started[PREVIEW_ROW]);
                    run.rows[FPS_ROW].status = CheckStatus::Skip;
                    run.rows[FPS_ROW].detail = "no frame to measure".into();
                    run.rows[CLEANUP_ROW].status = CheckStatus::Running;
                    run.rows[CLEANUP_ROW].detail = "Stopping timed-out preview".into();
                    run.phase = CheckPhase::PreviewStopWait;
                    run.step_started_ms = now;
                    effects.push(Effect::PreviewStop);
                }
            }
        }
    }

    pub(super) fn camera_check_tick_preview_measure(
        &mut self,
        run: &mut CameraCheckRun,
        now: u64,
        effects: &mut Vec<Effect>,
    ) {
        if matches!(
            self.preview.state,
            PreviewState::Error | PreviewState::Asleep | PreviewState::Unavailable
        ) {
            run.rows[FPS_ROW].status = CheckStatus::Fail;
            run.rows[FPS_ROW].detail = format!(
                "preview stop during measurement: {}",
                self.preview.state.label()
            );
            run.rows[FPS_ROW].duration_ms = now.saturating_sub(run.row_started[FPS_ROW]);
            run.rows[CLEANUP_ROW].status = CheckStatus::Running;
            run.rows[CLEANUP_ROW].detail = "Stopping preview after failure".into();
            run.phase = CheckPhase::PreviewStopWait;
            run.step_started_ms = now;
            effects.push(Effect::PreviewStop);
            return;
        }
        if now.saturating_sub(run.step_started_ms) < PREVIEW_MEASURE_MS {
            return;
        }
        let fps = self.preview.measured_fps;
        let dropped = self.preview.dropped_frames;
        let errors = self.preview.errors;
        let stalled = self.preview.stalled;
        let stale = self
            .preview
            .last_frame_age_ms
            .map(|age| age > 500)
            .unwrap_or(true);
        let ok = fps >= 20.0 && dropped == 0 && errors == 0 && !stalled && !stale;
        run.rows[FPS_ROW].status = if ok {
            CheckStatus::Pass
        } else {
            CheckStatus::Warn
        };
        run.rows[FPS_ROW].detail = format!(
            "{fps:.1} fps · dropped {dropped} · errors {errors} · stalled {stalled} · frame age {} ms",
            self.preview
                .last_frame_age_ms
                .map(|age| age.to_string())
                .unwrap_or_else(|| "?".into())
        );
        run.rows[FPS_ROW].duration_ms = now.saturating_sub(run.row_started[FPS_ROW]);
        run.rows[CLEANUP_ROW].status = CheckStatus::Running;
        run.rows[CLEANUP_ROW].detail = "Stopping preview".into();
        run.row_started[CLEANUP_ROW] = now;
        run.phase = CheckPhase::PreviewStopWait;
        run.step_started_ms = now;
        effects.push(Effect::PreviewStop);
    }
}

impl State {
    pub(super) fn current_pose(&self) -> Option<PoseReport> {
        match (self.pan, self.tilt) {
            (Some(pan), Some(tilt)) => Some(PoseReport { pan, tilt }),
            _ => None,
        }
    }

    pub(super) fn current_tracking_mode(&self) -> Option<String> {
        self.tracking.clone().or_else(|| {
            self.raw_state
                .as_ref()
                .and_then(|raw| raw.at("tracking.mode"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
    }

    pub(super) fn pose_near(&self, target: &PoseReport, tolerance: f32) -> bool {
        match (self.pan, self.tilt) {
            (Some(pan), Some(tilt)) => {
                (pan - target.pan).abs() <= tolerance && (tilt - target.tilt).abs() <= tolerance
            }
            _ => false,
        }
    }

    pub(super) fn can_write_tracking_mode(&self) -> bool {
        self.field("tracking.mode").is_some_and(|field| {
            field.writable && self.field_disable_reason("tracking.mode").is_none()
        })
    }
}
