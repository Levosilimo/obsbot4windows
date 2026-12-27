use obsbot_proto::description::Description;
use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState, Support, Usb};
use obsbot4windows_gui_core::layout::Layout;
use obsbot4windows_gui_core::model::{Effect, Hit, RectF, State, UiCommand};
use obsbot4windows_gui_core::painter::{Painter, TextAlign, TextStyle};
use obsbot4windows_gui_core::profile::{
    ChangeStatus, ImportPhase, PROFILE_MODEL, PROFILE_SCHEMA_VERSION, Profile, parse_profile,
    validate_profile,
};
use obsbot4windows_gui_core::theme::Color;
use obsbot4windows_gui_core::view::View;
use obsbot4windows_gui_core::views::draw_views;
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct MockPainter {
    labels: Vec<String>,
}

impl Painter for MockPainter {
    fn fill_round(&mut self, _rect: RectF, _radius: f32, _color: Color) {}
    fn stroke_round(&mut self, _rect: RectF, _radius: f32, _color: Color, _width: f32) {}
    fn circle(&mut self, _center: (f32, f32), _radius: f32, _color: Color) {}
    fn ring(&mut self, _center: (f32, f32), _radius: f32, _color: Color, _width: f32) {}
    fn line(&mut self, _from: (f32, f32), _to: (f32, f32), _color: Color, _width: f32) {}
    fn text(
        &mut self,
        _rect: RectF,
        value: &str,
        _style: TextStyle,
        _color: Color,
        _align: TextAlign,
    ) {
        self.labels.push(value.to_string());
    }
    fn measure_text(&mut self, value: &str, style: TextStyle) -> (f32, f32) {
        (
            value.chars().count() as f32 * style.size * 0.55,
            style.size * 1.4,
        )
    }
    fn preview_frame(&mut self, _pixels: &[u8], _size: (u32, u32), _seq: u64, _rect: RectF) {}
    fn push_clip(&mut self, _rect: RectF) {}
    fn pop_clip(&mut self) {}
}

fn proto_state() -> ProtoState {
    let mut state = ProtoState::new(true);
    for (path, value) in [
        ("asleep", json!(false)),
        ("on_air.active", json!(false)),
        ("on_air.apps", json!([])),
        ("gimbal.pan", json!(12.5)),
        ("gimbal.tilt", json!(-4.0)),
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

fn render(state: &mut State) -> MockPainter {
    let mut painter = MockPainter { labels: Vec::new() };
    let layout = Layout::for_client(1180.0, 820.0);
    {
        let mut view = View::new(&mut painter, state);
        draw_views(&mut view, &layout);
    }
    painter
}

fn command(effects: &[Effect]) -> Option<UiCommand> {
    effects.iter().find_map(|effect| match effect {
        Effect::Command(command) => Some(command.clone()),
        _ => None,
    })
}

fn profile(settings: Value) -> Profile {
    Profile {
        schema_version: PROFILE_SCHEMA_VERSION,
        model: PROFILE_MODEL.into(),
        created_at: "2026-12-27T10:00:00Z".into(),
        firmware: Some("6.2.5.3".into()),
        settings: serde_json::from_value(settings).unwrap(),
    }
}

#[test]
fn export_profile_is_versioned_writable_and_has_no_device_identifiers() {
    let state = connected_state();
    let json = state.profile_export_json().expect("export");
    assert!(!json.contains("sn:test-device-id"));
    assert!(!json.contains("SERIAL-SHOULD-NOT-EXPORT"));
    assert!(!json.contains("3564"));
    assert!(!json.contains("fef9"));
    assert!(!json.contains("usb-path-secret"));
    let exported = parse_profile(&json).expect("parse exported profile");
    assert_eq!(exported.schema_version, PROFILE_SCHEMA_VERSION);
    assert_eq!(exported.model, PROFILE_MODEL);
    assert!(exported.created_at.ends_with('Z'));
    assert_eq!(exported.firmware.as_deref(), Some("6.2.5.3"));
    assert_eq!(exported.settings.get("image.brightness"), Some(&json!(55)));
    for excluded in [
        "asleep",
        "on_air.active",
        "on_air.apps",
        "gimbal.pan",
        "gimbal.tilt",
        "image.frame_rate",
        "tracking.target.detected",
        "tracking.target.box",
        "presets",
        "views",
        "hand.return",
        "zone.return",
        "sleep.wake_zoom",
    ] {
        assert!(
            !exported.settings.contains_key(excluded),
            "{excluded} should not be exported"
        );
    }
    let plan = validate_profile(&state, &exported).expect("valid profile");
    assert!(plan.changes.is_empty());
}

#[test]
fn export_then_import_round_trips_with_no_changes() {
    let state = connected_state();
    let json = state.profile_export_json().unwrap();
    let parsed = parse_profile(&json).unwrap();
    let plan = validate_profile(&state, &parsed).unwrap();
    assert!(plan.changes.is_empty());
    let mut target = connected_state();
    let effects = target.begin_profile_import(&json, "backup.json");
    assert!(effects.contains(&Effect::Redraw));
    let import = target.profile_modal().expect("import modal");
    assert_eq!(import.phase, ImportPhase::Preview);
    assert!(import.plan.changes.is_empty());
    assert!(target.hit_disabled_reason(Hit::ProfileApply).is_some());
    let painter = render(&mut target);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("already matches the profile"))
    );
    assert!(painter.labels.iter().any(|label| label == "Cancel"));
}

#[test]
fn validation_rejects_schema_model_unknown_readonly_volatile_and_out_of_range() {
    let state = connected_state();
    let mut profile = profile(json!({
        "image.brightness": 42,
        "unknown.path": 1,
        "image.contrast": 9999,
        "tracking.mode": "not-a-mode",
        "image.mirror": "not-bool",
        "image.frame_rate": 30,
        "asleep": true,
        "usb.name": "BAD\u{00e9}",
        "hand.area.pan": {"min": -500, "max": 150},
        "audio.enabled": "not-bool"
    }));
    profile.schema_version = 99;
    profile.model = "othermodel".into();
    let errors = validate_profile(&state, &profile).expect_err("errors");
    let text = errors.join("\n");
    assert!(text.contains("schema_version 99"));
    assert!(text.contains("does not match camera model"));
    assert!(text.contains("unknown.path: unknown setting"));
    assert!(text.contains("image.contrast:"));
    assert!(text.contains("tracking.mode:"));
    assert!(text.contains("image.mirror:"));
    assert!(text.contains("image.frame_rate"));
    assert!(text.contains("asleep: setting is volatile"));
    assert!(text.contains("usb.name:"));
    assert!(text.contains("hand.area.pan"));
    assert!(text.contains("audio.enabled:"));
    assert!(errors.len() >= 9);
}

#[test]
fn nullable_values_are_validated_and_omitted_leaves_are_left_unchanged() {
    let state = connected_state();
    let clear = profile(json!({"power_on.settings.exposure.compensation": null}));
    let plan = validate_profile(&state, &clear).expect("nullable clear");

    assert_eq!(plan.changes.len(), 1);
    assert_eq!(
        plan.changes[0].path,
        "power_on.settings.exposure.compensation"
    );
    assert_eq!(plan.changes[0].new, Value::Null);
    assert_eq!(plan.changes[0].new_text, "not set");

    let bad = profile(json!({"image.brightness": null}));
    let errors = validate_profile(&state, &bad).expect_err("not nullable");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("cannot be cleared"))
    );

    let partial = profile(json!({"image.brightness": 60}));
    let plan = validate_profile(&state, &partial).unwrap();
    assert_eq!(plan.changes.len(), 1);
    assert_eq!(plan.changes[0].path, "image.brightness");
    assert_eq!(plan.changes[0].new, json!(60));
    assert_eq!(plan.changes[0].new_text, "60");
}

#[test]
fn diff_orders_restarting_and_destructive_changes_last() {
    let state = connected_state();
    let profile = profile(json!({
        "usb.name": "Other Name",
        "image.brightness": 60,
        "audio.enabled": false,
        "image.contrast": 55
    }));
    let plan = validate_profile(&state, &profile).expect("plan");
    let paths: Vec<_> = plan
        .changes
        .iter()
        .map(|change| change.path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec![
            "image.brightness",
            "image.contrast",
            "audio.enabled",
            "usb.name"
        ]
    );
    assert!(plan.changes[0].old.as_ref() == Some(&json!(55)));
    assert_eq!(plan.changes[0].old_text, "55");
    assert_eq!(plan.changes[0].new_text, "60");
    assert!(plan.changes[2].restart());
    assert!(plan.changes[3].restart());
}

#[test]
fn profile_import_previews_diff_and_applies_in_order_with_refresh() {
    let mut state = connected_state();
    let profile = profile(json!({
        "image.brightness": 60,
        "image.contrast": 55
    }));
    let text = serde_json::to_string(&profile).unwrap();
    state.begin_profile_import(&text, "diff.json");
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("1. image.brightness: 55"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("2. image.contrast: 50"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label == "Apply 2 change(s)")
    );
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::ProfileApply));

    let effects = state.apply_panel_hit(Hit::ProfileApply);
    assert_eq!(
        command(&effects),
        Some(UiCommand::Set {
            path: "image.brightness".into(),
            value: json!(60)
        })
    );
    let first = command(&effects).unwrap();
    state.apply_command_finished(&first, Ok(()));
    let pending = state.take_pending_effects();
    assert_eq!(command(&pending), Some(UiCommand::GetState));
    assert_eq!(
        state.profile_modal().unwrap().results[0],
        ChangeStatus::Applied
    );
    state.apply_command_finished(&UiCommand::GetState, Ok(()));
    let pending = state.take_pending_effects();
    assert_eq!(
        command(&pending),
        Some(UiCommand::Set {
            path: "image.contrast".into(),
            value: json!(55)
        })
    );
    let second = command(&pending).unwrap();
    state.apply_command_finished(&second, Ok(()));
    let pending = state.take_pending_effects();
    assert_eq!(command(&pending), Some(UiCommand::GetState));
    state.apply_command_finished(&UiCommand::GetState, Ok(()));
    let _ = state.take_pending_effects();
    assert_eq!(state.profile_modal().unwrap().phase, ImportPhase::Finished);
    assert_eq!(state.profile_modal().unwrap().applied_count(), 2);
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Done: 2 applied"))
    );
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::ProfileCancel));
    state.apply_panel_hit(Hit::ProfileCancel);
    assert!(state.modal.is_none());
}

#[test]
fn restarting_leaf_pauses_for_confirmation_and_can_be_skipped_or_applied() {
    let mut state = connected_state();
    let profile = profile(json!({
        "image.brightness": 60,
        "audio.enabled": false
    }));
    let text = serde_json::to_string(&profile).unwrap();
    state.begin_profile_import(&text, "restart.json");
    let effects = state.apply_panel_hit(Hit::ProfileApply);
    let first = command(&effects).unwrap();
    state.apply_command_finished(&first, Ok(()));
    let _ = state.take_pending_effects();
    state.apply_command_finished(&UiCommand::GetState, Ok(()));
    let pending = state.take_pending_effects();
    assert!(command(&pending).is_none());
    let import = state.profile_modal().unwrap();
    assert_eq!(import.phase, ImportPhase::ConfirmRestart);
    assert_eq!(import.confirm_change().unwrap().path, "audio.enabled");
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("restarts"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("audio.enabled"))
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::ProfileRestartSkip)
    );

    let effects = state.apply_panel_hit(Hit::ProfileRestartSkip);
    assert!(command(&effects).is_none());
    assert_eq!(state.profile_modal().unwrap().phase, ImportPhase::Finished);
    assert_eq!(state.profile_modal().unwrap().skipped_count(), 1);
    assert_eq!(
        state.profile_modal().unwrap().results[1],
        ChangeStatus::Skipped("skipped restarting setting".into())
    );
    state.apply_panel_hit(Hit::ProfileCancel);

    state.begin_profile_import(&text, "restart2.json");
    let effects = state.apply_panel_hit(Hit::ProfileApply);
    let first = command(&effects).unwrap();
    state.apply_command_finished(&first, Ok(()));
    let _ = state.take_pending_effects();
    state.apply_command_finished(&UiCommand::GetState, Ok(()));
    let _ = state.take_pending_effects();
    assert_eq!(
        state.profile_modal().unwrap().phase,
        ImportPhase::ConfirmRestart
    );
    let effects = state.apply_panel_hit(Hit::ProfileRestartApply);
    assert_eq!(
        command(&effects),
        Some(UiCommand::Set {
            path: "audio.enabled".into(),
            value: json!(false)
        })
    );
}

#[test]
fn apply_stops_on_first_failure_and_reports_it() {
    let mut state = connected_state();
    let profile = profile(json!({
        "image.brightness": 60,
        "image.contrast": 55
    }));
    let text = serde_json::to_string(&profile).unwrap();
    state.begin_profile_import(&text, "fail.json");
    let effects = state.apply_panel_hit(Hit::ProfileApply);
    let first = command(&effects).unwrap();
    state.apply_command_finished(&first, Err("camera refused".into()));
    let pending = state.take_pending_effects();
    assert!(command(&pending).is_none());
    let import = state.profile_modal().unwrap();
    assert_eq!(import.phase, ImportPhase::Failed);
    assert_eq!(import.error.as_deref(), Some("camera refused"));
    assert_eq!(
        import.results[0],
        ChangeStatus::Failed("camera refused".into())
    );
    assert_eq!(import.results[1], ChangeStatus::Pending);
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Import stopped"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("camera refused"))
    );
}

#[test]
fn malformed_profile_opens_rejected_modal_and_shows_errors() {
    let mut state = connected_state();
    state.begin_profile_import("{not json", "bad.json");
    let import = state.profile_modal().expect("rejected modal");
    assert_eq!(import.phase, ImportPhase::Rejected);
    assert!(!import.errors.is_empty());
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Import profile bad.json"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Profile rejected"))
    );
    assert!(state.hit_disabled_reason(Hit::ProfileApply).is_some());
    state.apply_panel_hit(Hit::ProfileCancel);
    assert!(state.modal.is_none());
}

#[test]
fn diagnostics_exposes_export_and_import_profile_actions() {
    let mut state = connected_state();
    let diagnostics = state
        .panels
        .iter()
        .position(|panel| panel.id == "diagnostics")
        .unwrap();
    state.apply_panel_hit(Hit::Nav(diagnostics));
    let _ = render(&mut state);
    state.scroll_by(100000.0);
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Export profile"));
    assert!(painter.labels.iter().any(|label| label == "Import profile"));
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::DiagnosticsExportProfile)
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::DiagnosticsImportProfile)
    );
    let effects = state.apply_panel_hit(Hit::DiagnosticsExportProfile);
    assert!(effects.contains(&Effect::ExportProfile));
    let effects = state.apply_panel_hit(Hit::DiagnosticsImportProfile);
    assert!(effects.contains(&Effect::ImportProfile));
}
