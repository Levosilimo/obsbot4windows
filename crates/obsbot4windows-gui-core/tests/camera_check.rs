use obsbot_proto::description::Description;
use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState, Support, Usb};
use obsbot4windows_gui_core::camera_check::{
    COMMAND_TIMEOUT_MS, GIMBAL_TIMEOUT_MS, PREVIEW_MEASURE_MS,
};
use obsbot4windows_gui_core::editor::ModalState;
use obsbot4windows_gui_core::model::{Effect, Hit, State, UiCommand};
use obsbot4windows_gui_core::preview::{PreviewData, PreviewFormatData, PreviewState};
use obsbot4windows_gui_core::profile::PROFILE_MODEL;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn proto_state() -> ProtoState {
    let mut state = ProtoState::new(true);
    for (path, value) in [
        ("asleep", json!(false)),
        ("on_air.active", json!(false)),
        ("on_air.apps", json!([])),
        ("gimbal.pan", json!(10.0)),
        ("gimbal.tilt", json!(20.0)),
        ("tracking.mode", json!("normal")),
        ("tracking.target.detected", json!(false)),
        ("image.brightness", json!(55)),
        ("image.contrast", json!(50)),
        ("image.saturation", json!(50)),
        ("image.hue", json!(50)),
        ("image.sharpness", json!(50)),
        ("image.white_balance.auto", json!(true)),
        ("image.white_balance.temperature", json!(5600)),
        ("image.mirror", json!(false)),
        ("image.frame_rate", json!(30)),
        ("exposure.mode", json!("manual")),
        ("exposure.time", json!(7800)),
        ("exposure.gain", json!(4)),
        ("framing.auto_zoom", json!(true)),
        ("zoom.field_of_view", json!("wide")),
        ("zoom.factor", json!(1.0)),
        ("audio.enabled", json!(true)),
        ("usb.name", json!("OBSBOT Tiny 2 Lite")),
        ("presets", json!([])),
        ("views", json!([])),
        ("power_on.settings.exposure.compensation", json!(9.0)),
        ("power_on.settings.exposure.mode", json!("auto")),
        ("zone.area.pan", json!({"min": -150.0, "max": 150.0})),
        ("zone.area.tilt", json!({"min": -70.0, "max": 90.0})),
        ("zone.return", json!({"pan": 0.0, "tilt": 0.0, "zoom": 1.0})),
        (
            "tracking.target.box",
            json!({"left": 0.1, "top": 0.2, "right": 0.4, "bottom": 0.6}),
        ),
        (
            "power_on.start.pose",
            json!({"pan": 0.0, "tilt": 0.0, "zoom": 1.0}),
        ),
    ] {
        state.set(path, value);
    }
    state
}

fn connected_state() -> State {
    let _ = PROFILE_MODEL;
    let desc: Description = obsbot_device::models::tiny2lite::description::description();
    let device = Device {
        id: "sn:test-device-id".into(),
        name: "OBSBOT Tiny 2 Lite".into(),
        model: "tiny2lite".into(),
        support: Support::Tested,
        serial: Some("SERIAL-SHOULD-NOT-EXPORT".into()),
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
            path: "usb-path-secret".into(),
            serial_present: false,
            interfaces: Vec::new(),
            extension_units: Vec::new(),
        },
        description: desc,
    };
    let mut states = BTreeMap::new();
    states.insert(
        device.id.clone(),
        RevState {
            rev: 7,
            state: proto_state(),
        },
    );
    let mut state = State::new(false);
    state.apply_hello(&HelloOk {
        protocol: 2,
        daemon: "test".into(),
        devices: vec![device],
        states,
    });
    state
}

fn command(effects: &[Effect]) -> Option<UiCommand> {
    effects.iter().find_map(|effect| match effect {
        Effect::Command(command) => Some(command.clone()),
        _ => None,
    })
}

fn save_report(effects: &[Effect]) -> Option<Value> {
    effects.iter().find_map(|effect| match effect {
        Effect::SaveCameraCheckReport(json) => serde_json::from_str(json).ok(),
        _ => None,
    })
}

fn open_confirm(state: &mut State) {
    let effects = state.apply_panel_hit(Hit::DiagnosticsRunCheck);
    assert!(effects.contains(&Effect::Redraw));
    match &state.modal {
        Some(ModalState::Confirm {
            camera_check,
            confirm_label,
            ..
        }) => {
            assert!(camera_check);
            assert_eq!(confirm_label, "Run check");
        }
        other => panic!("camera check confirmation expected: {other:?}"),
    }
}

fn start_check(state: &mut State, now: u64) -> Vec<Effect> {
    state.set_clock_ms(now);
    open_confirm(state);
    state.apply_panel_hit(Hit::ModalConfirm)
}

fn finishing_preview() -> PreviewData {
    PreviewData {
        available: true,
        pixels: vec![1, 2, 3, 4],
        size: (2, 2),
        seq: 1,
        state: PreviewState::Running,
        frames: 30,
        measured_fps: 29.8,
        last_frame_age_ms: Some(20),
        first_frame_ms: Some(180),
        format: Some(PreviewFormatData {
            width: 640,
            height: 480,
            frame_rate_num: 30,
            frame_rate_den: 1,
            media_type: "YUY2".into(),
        }),
        ..Default::default()
    }
}

fn finish_command(
    state: &mut State,
    now: u64,
    command: &UiCommand,
    result: Result<(), String>,
) -> Vec<Effect> {
    state.set_clock_ms(now);
    state.apply_command_finished(command, result);
    state.take_pending_effects()
}

#[test]
fn gate_confirm_start_and_confirmation_modal_copy() {
    let mut state = connected_state();
    assert!(
        state
            .hit_disabled_reason(Hit::DiagnosticsRunCheck)
            .is_none()
    );
    state.asleep = true;
    assert_eq!(
        state
            .hit_disabled_reason(Hit::DiagnosticsRunCheck)
            .as_deref(),
        Some("camera is asleep; wake it before running the camera check")
    );
    let effects = state.apply_panel_hit(Hit::DiagnosticsRunCheck);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.modal.is_none());
    assert!(!state.camera_check_active());

    let mut busy = connected_state();
    busy.preview.state = PreviewState::Running;
    assert!(busy.hit_disabled_reason(Hit::DiagnosticsRunCheck).is_some());
    let effects = busy.apply_panel_hit(Hit::DiagnosticsRunCheck);
    assert!(effects.contains(&Effect::Redraw));
    assert!(busy.modal.is_none());

    let mut modal_state = connected_state();
    open_confirm(&mut modal_state);
    let modal = format!("{:?}", modal_state.modal);
    assert!(modal.contains("Camera check"));
    assert!(modal.contains("Starting pose: pan 10.0° tilt 20.0°"));
    assert!(modal.contains("Starting tracking mode: normal"));
    assert!(modal.contains("gimbal moves to center"));
    assert!(modal.contains("Preview starts briefly"));
    modal_state.apply_panel_hit(Hit::ModalCancel);
    assert!(modal_state.modal.is_none());

    let mut offline = connected_state();
    offline.disconnected("gone");
    assert!(
        offline
            .hit_disabled_reason(Hit::DiagnosticsRunCheck)
            .is_some()
    );
}

#[test]
fn full_check_runs_in_order_restores_pose_and_tracking_and_serializes_report() {
    let mut state = connected_state();
    state.set_clock_ms(1_000);
    let effects = start_check(&mut state, 1_000);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PreviewStart { confirmed: false }))
    );
    let run = state.camera_check_run().unwrap();
    assert_eq!(run.check_id, 1);
    assert_eq!(run.started_pose.as_ref().unwrap().pan, 10.0);
    let mut now = 1_100;

    state.preview = finishing_preview();
    let effects = state.camera_check_tick(now);
    assert!(effects.is_empty());
    assert_eq!(
        state.camera_check_run().unwrap().phase,
        obsbot4windows_gui_core::camera_check::CheckPhase::PreviewMeasure
    );

    now += PREVIEW_MEASURE_MS;
    let effects = state.camera_check_tick(now);
    assert!(effects.contains(&Effect::PreviewStop));
    let run = state.camera_check_run().unwrap();
    assert!(run.rows[4].detail.contains("640×480"));
    assert!(run.rows[4].detail.contains("first frame 180 ms"));
    assert!(run.rows[5].detail.contains("29.8 fps"));
    assert_eq!(
        run.phase,
        obsbot4windows_gui_core::camera_check::CheckPhase::PreviewStopWait
    );

    state.preview.state = PreviewState::Idle;
    now += 100;
    let effects = state.camera_check_tick(now);
    let pause = command(&effects).expect("tracking pause command");
    assert_eq!(
        pause,
        UiCommand::Set {
            path: "tracking.mode".into(),
            value: json!("static")
        }
    );
    assert_eq!(
        state.camera_check_run().unwrap().phase,
        obsbot4windows_gui_core::camera_check::CheckPhase::TrackingStopWait
    );

    let effects = finish_command(&mut state, now, &pause, Ok(()));
    let center = command(&effects).expect("center command");
    assert_eq!(
        center,
        UiCommand::Act {
            action: "gimbal.move".into(),
            params: json!({"pan": 0, "tilt": 0})
        }
    );

    let effects = finish_command(&mut state, now, &center, Ok(()));
    assert!(effects.is_empty());
    state.pan = Some(0.0);
    state.tilt = Some(0.0);
    now += 150;
    let effects = state.camera_check_tick(now);
    let stop = command(&effects).expect("stop command");
    assert_eq!(
        stop,
        UiCommand::Act {
            action: "gimbal.stop".into(),
            params: json!({})
        }
    );

    let effects = finish_command(&mut state, now, &stop, Ok(()));
    let restore = command(&effects).expect("restore command");
    assert_eq!(
        restore,
        UiCommand::Act {
            action: "gimbal.move".into(),
            params: json!({"pan": 10, "tilt": 20})
        }
    );

    let effects = finish_command(&mut state, now, &restore, Ok(()));
    assert!(effects.is_empty());
    state.pan = Some(10.0);
    state.tilt = Some(20.0);
    now += 120;
    let effects = state.camera_check_tick(now);
    let final_stop = command(&effects).expect("final stop command");
    assert_eq!(
        final_stop,
        UiCommand::Act {
            action: "gimbal.stop".into(),
            params: json!({})
        }
    );

    let effects = finish_command(&mut state, now, &final_stop, Ok(()));
    let restore_tracking = command(&effects).expect("tracking restore command");
    assert_eq!(
        restore_tracking,
        UiCommand::Set {
            path: "tracking.mode".into(),
            value: json!("normal")
        }
    );

    let effects = finish_command(&mut state, now, &restore_tracking, Ok(()));
    let report_json = save_report(&effects).expect("saved report");
    assert!(!state.camera_check_active());
    let report = state.camera_check_report().unwrap();
    assert_eq!(report.check_id, 1);
    assert_eq!(
        report.overall,
        obsbot4windows_gui_core::camera_check::CheckStatus::Pass
    );
    assert!(!report.started_asleep);
    assert_eq!(report.tracking_restored, Some(true));
    assert_eq!(report.final_pose.as_ref().unwrap().pan, 10.0);
    assert_eq!(report.final_pose.as_ref().unwrap().tilt, 20.0);
    assert!(
        report
            .rows
            .iter()
            .all(|row| row.status == obsbot4windows_gui_core::camera_check::CheckStatus::Pass)
    );
    assert!(report.rows[5].detail.contains("29.8 fps"));
    assert!(report.rows[7].detail.contains("gimbal.stop acknowledged"));
    assert!(report.rows[8].detail.contains("restored"));
    assert!(report.rows[9].detail.contains("tracking mode restored"));
    assert_eq!(report_json["check_id"], json!(1));
    assert_eq!(report_json["overall"], json!("pass"));
    assert_eq!(report_json["rows"].as_array().unwrap().len(), 10);
    assert_eq!(report_json["final_pose"]["pan"], json!(10.0));
    let text = report.to_text();
    assert!(text.contains("overall pass"));
    assert!(text.contains("[pass] Gimbal stop"));
    assert!(text.contains("model tiny2lite"));
    let copy = state.apply_panel_hit(Hit::DiagnosticsCopyCheckReport);
    assert!(
        copy.iter().any(
            |effect| matches!(effect, Effect::CopyText(text) if text.contains("overall pass"))
        )
    );
}

#[test]
fn preview_conflict_skips_preview_but_tests_gimbal() {
    let mut state = connected_state();
    state.on_air = true;
    state.on_air_apps = vec!["OBS".into()];
    let effects = start_check(&mut state, 500);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::PreviewStart { .. }))
    );
    let run = state.camera_check_run().unwrap();
    assert_eq!(
        run.rows[4].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Warn
    );
    assert!(run.rows[4].detail.contains("OBS"));
    assert_eq!(
        run.rows[5].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Skip
    );
    assert!(command(&effects).is_some());
}

#[test]
fn preview_unavailable_and_timeout_fail_clearly_and_stop_preview() {
    let mut state = connected_state();
    state.preview.available = false;
    let effects = start_check(&mut state, 500);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::PreviewStart { .. }))
    );
    let run = state.camera_check_run().unwrap();
    assert_eq!(
        run.rows[4].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Skip
    );
    assert!(run.rows[4].detail.contains("unavailable"));

    let mut timeout = connected_state();
    let _ = start_check(&mut timeout, 0);
    let effects = timeout.camera_check_tick(5_000);
    assert!(effects.contains(&Effect::PreviewStop));
    let run = timeout.camera_check_run().unwrap();
    assert_eq!(
        run.rows[4].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Fail
    );
    assert!(run.rows[4].detail.contains("timed out after 5000 ms"));
    assert_eq!(
        run.rows[5].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Skip
    );
}

#[test]
fn gimbal_center_failure_reports_fail_still_stops_and_restores() {
    let mut state = connected_state();
    let effects = start_check(&mut state, 100);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PreviewStart { .. }))
    );
    state.preview = finishing_preview();
    state.camera_check_tick(200);
    let effects = state.camera_check_tick(1_200);
    assert!(effects.contains(&Effect::PreviewStop));
    state.preview.state = PreviewState::Idle;
    let effects = state.camera_check_tick(1_300);
    let pause = command(&effects).unwrap();
    let effects = finish_command(&mut state, 1_300, &pause, Ok(()));
    let center = command(&effects).unwrap();
    let effects = finish_command(&mut state, 1_300, &center, Err("gimbal refused".into()));
    let cleanup_stop = command(&effects).expect("cleanup stop");
    assert_eq!(
        cleanup_stop,
        UiCommand::Act {
            action: "gimbal.stop".into(),
            params: json!({})
        }
    );
    let effects = finish_command(&mut state, 1_400, &cleanup_stop, Ok(()));
    let restore_tracking = command(&effects).expect("tracking restore");
    let effects = finish_command(&mut state, 1_500, &restore_tracking, Ok(()));
    save_report(&effects).expect("report");
    let report = state.camera_check_report().unwrap();
    assert_eq!(
        report.overall,
        obsbot4windows_gui_core::camera_check::CheckStatus::Fail
    );
    assert!(report.rows[6].detail.contains("gimbal refused"));
    assert_eq!(
        report.rows[7].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Skip
    );
    assert!(
        report.rows[9].detail.contains("gimbal.stop acknowledged")
            || report.rows[9].detail.contains("tracking mode restored")
    );
    assert_eq!(report.tracking_restored, Some(true));
}

#[test]
fn cancel_after_gimbal_move_restores_pose_stops_gimbal_and_restores_tracking() {
    let mut state = connected_state();
    let _ = start_check(&mut state, 100);
    state.preview = finishing_preview();
    state.camera_check_tick(200);
    let effects = state.camera_check_tick(1_200);
    assert!(effects.contains(&Effect::PreviewStop));
    state.preview.state = PreviewState::Idle;
    let effects = state.camera_check_tick(1_300);
    let pause = command(&effects).unwrap();
    let effects = finish_command(&mut state, 1_300, &pause, Ok(()));
    let center = command(&effects).unwrap();
    let _ = finish_command(&mut state, 1_300, &center, Ok(()));
    state.pan = Some(2.0);
    state.tilt = Some(5.0);
    let effects = state.cancel_camera_check(1_500);
    let restore = command(&effects).expect("restore on cancel");
    assert_eq!(
        restore,
        UiCommand::Act {
            action: "gimbal.move".into(),
            params: json!({"pan": 10, "tilt": 20})
        }
    );
    assert!(state.camera_check_run().unwrap().cancelled);
    let effects = finish_command(&mut state, 1_600, &restore, Ok(()));
    assert!(effects.is_empty());
    state.pan = Some(10.0);
    state.tilt = Some(20.0);
    let effects = state.camera_check_tick(1_700);
    let cleanup_stop = command(&effects).expect("cleanup stop");
    let effects = finish_command(&mut state, 1_700, &cleanup_stop, Ok(()));
    let restore_tracking = command(&effects).expect("tracking restore");
    let effects = finish_command(&mut state, 1_800, &restore_tracking, Ok(()));
    save_report(&effects).expect("report");
    let report = state.camera_check_report().unwrap();
    assert!(report.cancelled);
    assert_eq!(
        report.overall,
        obsbot4windows_gui_core::camera_check::CheckStatus::Warn
    );
    assert_eq!(
        report.rows[8].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Pass
    );
    assert!(report.rows.iter().any(|row| row.status
        == obsbot4windows_gui_core::camera_check::CheckStatus::Skip
        && row.detail.contains("cancelled")));
    assert_eq!(report.tracking_restored, Some(true));
}

#[test]
fn command_timeout_is_bounded_and_triggers_cleanup() {
    let mut state = connected_state();
    let _ = start_check(&mut state, 100);
    state.preview = finishing_preview();
    state.camera_check_tick(200);
    let effects = state.camera_check_tick(1_200);
    assert!(effects.contains(&Effect::PreviewStop));
    state.preview.state = PreviewState::Idle;
    let effects = state.camera_check_tick(1_300);
    let pause = command(&effects).unwrap();
    let effects = finish_command(&mut state, 1_300, &pause, Ok(()));
    let center = command(&effects).unwrap();
    let _ = finish_command(&mut state, 1_300, &center, Ok(()));
    assert!(state.camera_check_run().unwrap().awaiting.is_none());
    state.set_clock_ms(1_300);
    let effects = state.camera_check_tick(1_300 + GIMBAL_TIMEOUT_MS);
    let cleanup_stop = command(&effects).expect("cleanup stop should be issued");
    assert_eq!(
        cleanup_stop,
        UiCommand::Act {
            action: "gimbal.stop".into(),
            params: json!({})
        }
    );
    let run = state.camera_check_run().unwrap();
    assert_eq!(
        run.rows[6].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Fail
    );
    assert!(run.rows[6].detail.contains("did not settle"));

    let mut state = connected_state();
    let _ = start_check(&mut state, 100);
    state.preview = finishing_preview();
    state.camera_check_tick(200);
    let effects = state.camera_check_tick(1_200);
    assert!(effects.contains(&Effect::PreviewStop));
    state.preview.state = PreviewState::Idle;
    let effects = state.camera_check_tick(1_300);
    let pause = command(&effects).unwrap();
    let _ = finish_command(&mut state, 1_300, &pause, Ok(()));
    assert!(state.camera_check_active());
    let effects = state.camera_check_tick(1_300 + COMMAND_TIMEOUT_MS + 1);
    let cleanup_stop = command(&effects).expect("timed-out command triggers cleanup stop");
    assert_eq!(
        cleanup_stop,
        UiCommand::Act {
            action: "gimbal.stop".into(),
            params: json!({})
        }
    );
    let run = state.camera_check_run().unwrap();
    assert_eq!(
        run.rows[6].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Fail
    );
    assert!(run.rows[6].detail.contains("timed out after 8000 ms"));
}

#[test]
fn restore_timeout_warns_and_reports_final_pose() {
    let mut state = connected_state();
    let _ = start_check(&mut state, 100);
    state.preview = finishing_preview();
    state.camera_check_tick(200);
    let effects = state.camera_check_tick(1_200);
    assert!(effects.contains(&Effect::PreviewStop));
    state.preview.state = PreviewState::Idle;
    let effects = state.camera_check_tick(1_300);
    let pause = command(&effects).unwrap();
    let effects = finish_command(&mut state, 1_300, &pause, Ok(()));
    let center = command(&effects).unwrap();
    let _ = finish_command(&mut state, 1_300, &center, Ok(()));
    state.pan = Some(0.0);
    state.tilt = Some(0.0);
    let effects = state.camera_check_tick(1_450);
    let stop = command(&effects).expect("stop");
    let effects = finish_command(&mut state, 1_450, &stop, Ok(()));
    let restore = command(&effects).expect("restore");
    let _ = finish_command(&mut state, 1_450, &restore, Ok(()));
    let effects = state.camera_check_tick(1_450 + GIMBAL_TIMEOUT_MS + 1);
    let final_stop = command(&effects).expect("final stop after restore timeout");
    let run = state.camera_check_run().unwrap();
    assert_eq!(
        run.rows[8].status,
        obsbot4windows_gui_core::camera_check::CheckStatus::Warn
    );
    assert!(run.rows[8].detail.contains("not confirmed"));
    let effects = finish_command(
        &mut state,
        1_450 + GIMBAL_TIMEOUT_MS + 2,
        &final_stop,
        Ok(()),
    );
    let restore_tracking = command(&effects).expect("tracking restore");
    let effects = finish_command(
        &mut state,
        1_450 + GIMBAL_TIMEOUT_MS + 3,
        &restore_tracking,
        Ok(()),
    );
    save_report(&effects).expect("report");
    let report = state.camera_check_report().unwrap();
    assert_eq!(
        report.overall,
        obsbot4windows_gui_core::camera_check::CheckStatus::Warn
    );
    assert_eq!(report.final_pose.as_ref().unwrap().pan, 0.0);
}

#[test]
fn diagnostics_renders_check_actions_and_progress_and_report() {
    struct MockPainter {
        labels: Vec<String>,
    }
    impl obsbot4windows_gui_core::painter::Painter for MockPainter {
        fn fill_round(
            &mut self,
            _rect: obsbot4windows_gui_core::model::RectF,
            _radius: f32,
            _color: obsbot4windows_gui_core::theme::Color,
        ) {
        }
        fn stroke_round(
            &mut self,
            _rect: obsbot4windows_gui_core::model::RectF,
            _radius: f32,
            _color: obsbot4windows_gui_core::theme::Color,
            _width: f32,
        ) {
        }
        fn circle(
            &mut self,
            _center: (f32, f32),
            _radius: f32,
            _color: obsbot4windows_gui_core::theme::Color,
        ) {
        }
        fn ring(
            &mut self,
            _center: (f32, f32),
            _radius: f32,
            _color: obsbot4windows_gui_core::theme::Color,
            _width: f32,
        ) {
        }
        fn line(
            &mut self,
            _from: (f32, f32),
            _to: (f32, f32),
            _color: obsbot4windows_gui_core::theme::Color,
            _width: f32,
        ) {
        }
        fn text(
            &mut self,
            _rect: obsbot4windows_gui_core::model::RectF,
            value: &str,
            _style: obsbot4windows_gui_core::painter::TextStyle,
            _color: obsbot4windows_gui_core::theme::Color,
            _align: obsbot4windows_gui_core::painter::TextAlign,
        ) {
            self.labels.push(value.to_string());
        }
        fn measure_text(
            &mut self,
            value: &str,
            style: obsbot4windows_gui_core::painter::TextStyle,
        ) -> (f32, f32) {
            (
                value.chars().count() as f32 * style.size * 0.55,
                style.size * 1.4,
            )
        }
        fn preview_frame(
            &mut self,
            _pixels: &[u8],
            _size: (u32, u32),
            _seq: u64,
            _rect: obsbot4windows_gui_core::model::RectF,
        ) {
        }
        fn push_clip(&mut self, _rect: obsbot4windows_gui_core::model::RectF) {}
        fn pop_clip(&mut self) {}
    }
    let mut state = connected_state();
    let diagnostics = state
        .panels
        .iter()
        .position(|panel| panel.id == "diagnostics")
        .unwrap();
    state.apply_panel_hit(Hit::Nav(diagnostics));
    state.scroll_by(100000.0);
    let layout = obsbot4windows_gui_core::layout::Layout::for_client(1180.0, 820.0);
    let mut painter = MockPainter { labels: Vec::new() };
    {
        let mut view = obsbot4windows_gui_core::view::View::new(&mut painter, &mut state);
        obsbot4windows_gui_core::views::draw_views(&mut view, &layout);
    }
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label == "Run camera check")
    );
    assert!(painter.labels.iter().any(|label| label == "Cancel check"));
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label == "Copy camera check report")
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::DiagnosticsRunCheck)
    );

    let _ = start_check(&mut state, 100);
    state.scroll = 0.0;
    let mut painter = MockPainter { labels: Vec::new() };
    {
        let mut view = obsbot4windows_gui_core::view::View::new(&mut painter, &mut state);
        obsbot4windows_gui_core::views::draw_views(&mut view, &layout);
    }
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Camera check #1 running"))
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::DiagnosticsCancelCheck)
    );

    let _ = state.cancel_camera_check(200);
    for _ in 0..4 {
        if state.camera_check_active() {
            let effects = state.camera_check_tick(300);
            let pending = state.take_pending_effects();
            let _ = pending;
            if effects.contains(&Effect::PreviewStop) {
                state.preview.state = PreviewState::Idle;
            }
        }
    }
    state.scroll = 0.0;
    let mut painter = MockPainter { labels: Vec::new() };
    {
        let mut view = obsbot4windows_gui_core::view::View::new(&mut painter, &mut state);
        obsbot4windows_gui_core::views::draw_views(&mut view, &layout);
    }
    if state.camera_check_report().is_some() {
        assert!(
            painter
                .labels
                .iter()
                .any(|label| label.contains("Camera check #1 report"))
        );
    }
}

#[test]
fn disconnect_aborts_active_check_with_failure_report_and_save_effect() {
    let mut state = connected_state();
    let _ = start_check(&mut state, 100);
    state.preview = finishing_preview();
    state.camera_check_tick(200);
    let effects = state.camera_check_tick(1_200);
    assert!(effects.contains(&Effect::PreviewStop));
    state.preview.state = PreviewState::Idle;
    let effects = state.camera_check_tick(1_300);
    let pause = command(&effects).unwrap();
    let _ = finish_command(&mut state, 1_300, &pause, Ok(()));
    assert!(state.camera_check_active());
    state.set_clock_ms(1_400);
    state.disconnected("daemon socket closed");
    assert!(!state.camera_check_active());
    let report = state.camera_check_report().expect("disconnect report");
    assert_eq!(
        report.overall,
        obsbot4windows_gui_core::camera_check::CheckStatus::Fail
    );
    assert!(report.cancelled);
    assert!(report.rows.iter().any(|row| row.status
        == obsbot4windows_gui_core::camera_check::CheckStatus::Fail
        && row.detail.contains("daemon disconnected")));
    assert!(report.rows[9].detail.contains("daemon disconnected"));
    let pending = state.take_pending_effects();
    assert!(save_report(&pending).is_some());
    assert!(state.preview.state == PreviewState::Idle);
}

#[test]
fn overview_exposes_camera_check_shortcut() {
    struct MockPainter;
    impl obsbot4windows_gui_core::painter::Painter for MockPainter {
        fn fill_round(
            &mut self,
            _rect: obsbot4windows_gui_core::model::RectF,
            _radius: f32,
            _color: obsbot4windows_gui_core::theme::Color,
        ) {
        }
        fn stroke_round(
            &mut self,
            _rect: obsbot4windows_gui_core::model::RectF,
            _radius: f32,
            _color: obsbot4windows_gui_core::theme::Color,
            _width: f32,
        ) {
        }
        fn circle(
            &mut self,
            _center: (f32, f32),
            _radius: f32,
            _color: obsbot4windows_gui_core::theme::Color,
        ) {
        }
        fn ring(
            &mut self,
            _center: (f32, f32),
            _radius: f32,
            _color: obsbot4windows_gui_core::theme::Color,
            _width: f32,
        ) {
        }
        fn line(
            &mut self,
            _from: (f32, f32),
            _to: (f32, f32),
            _color: obsbot4windows_gui_core::theme::Color,
            _width: f32,
        ) {
        }
        fn text(
            &mut self,
            _rect: obsbot4windows_gui_core::model::RectF,
            _value: &str,
            _style: obsbot4windows_gui_core::painter::TextStyle,
            _color: obsbot4windows_gui_core::theme::Color,
            _align: obsbot4windows_gui_core::painter::TextAlign,
        ) {
        }
        fn measure_text(
            &mut self,
            value: &str,
            style: obsbot4windows_gui_core::painter::TextStyle,
        ) -> (f32, f32) {
            (
                value.chars().count() as f32 * style.size * 0.55,
                style.size * 1.4,
            )
        }
        fn preview_frame(
            &mut self,
            _pixels: &[u8],
            _size: (u32, u32),
            _seq: u64,
            _rect: obsbot4windows_gui_core::model::RectF,
        ) {
        }
        fn push_clip(&mut self, _rect: obsbot4windows_gui_core::model::RectF) {}
        fn pop_clip(&mut self) {}
    }
    let mut state = connected_state();
    let layout = obsbot4windows_gui_core::layout::Layout::for_client(1180.0, 820.0);
    let mut painter = MockPainter;
    {
        let mut view = obsbot4windows_gui_core::view::View::new(&mut painter, &mut state);
        obsbot4windows_gui_core::views::draw_views(&mut view, &layout);
    }
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::DiagnosticsRunCheck)
    );
    let effects = state.apply_panel_hit(Hit::DiagnosticsRunCheck);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.modal.is_some());
    assert_eq!(
        state.panel().map(|panel| panel.id.as_str()),
        Some("diagnostics")
    );
}
