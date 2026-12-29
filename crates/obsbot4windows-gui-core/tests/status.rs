use obsbot_proto::description::{Description, Support, Usb};
use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState};
use obsbot4windows_gui_core::camera_check::{CameraCheckReport, CameraCheckRow, CheckStatus};
use obsbot4windows_gui_core::model::{ConnectionState, Hit, State, UiCommand};
use obsbot4windows_gui_core::status::{StatusSeverity, status_items};
use serde_json::json;
use std::collections::BTreeMap;

fn camera_device(serial: &str, model: &str) -> Device {
    let description: Description = obsbot_device::models::tiny2lite::description::description();
    Device {
        id: format!("sn:{serial}"),
        name: format!("OBSBOT Tiny 2 Lite {serial}"),
        model: model.into(),
        support: Support::Tested,
        serial: Some(serial.into()),
        firmware: Some("6.2.5.3".into()),
        video_node: Some("video0".into()),
        available: true,
        replaced_by: None,
        leased_by: None,
        usb: Usb {
            vendor: "3564".into(),
            product: "fef9".into(),
            product_name: Some("OBSBOT Tiny 2 Lite".into()),
            bcd_device: "0510".into(),
            path: "1-2".into(),
            serial_present: true,
            interfaces: vec!["0e".into()],
            extension_units: Vec::new(),
        },
        description,
    }
}

fn camera_state(asleep: bool, on_air: bool) -> ProtoState {
    let mut state = ProtoState::new(true);
    state.set("available", json!(true));
    state.set("asleep", json!(asleep));
    state.set("on_air.active", json!(on_air));
    state.set("on_air.apps", json!([]));
    state.set("tracking.mode", json!("static"));
    state.set("presets", json!([{"slot": 0, "name": "Desk"}]));
    state.set("views", json!([]));
    state
}

fn connected_state() -> State {
    let device = camera_device("A", "tiny2lite");
    let hello = HelloOk {
        protocol: 2,
        daemon: "1.5.0".into(),
        devices: vec![device.clone()],
        states: BTreeMap::from([(
            device.id.clone(),
            RevState {
                rev: 3,
                state: camera_state(false, false),
            },
        )]),
    };
    let mut state = State::new(false);
    state.apply_hello(&hello);
    state
}

#[test]
fn disconnected_status_replaces_stale_connected_live_items() {
    let mut state = connected_state();
    assert!(
        status_items(&state)
            .iter()
            .any(|item| item.title == "Camera ready")
    );
    state.disconnected("pipe closed");
    assert!(matches!(state.connection, ConnectionState::Disconnected(_)));
    let items = status_items(&state);
    assert_eq!(items[0].severity, StatusSeverity::Error);
    assert_eq!(items[0].title, "Daemon disconnected");
    assert!(items[0].detail.contains("pipe closed"));
    assert!(
        items[0]
            .action
            .as_ref()
            .is_some_and(|action| action.hit == Hit::Refresh)
    );
    assert!(items.iter().all(|item| item.title != "Camera ready"));
    assert!(items.iter().all(|item| item.title != "Preview live"));
}

#[test]
fn status_prioritizes_errors_warnings_pending_and_actions() {
    let mut state = connected_state();
    state.error = Some("camera refused write".into());
    state.asleep = true;
    state.pending.insert("usb.name".into());
    state.unread.insert("presets".into());
    state.preview.state = obsbot4windows_gui_core::preview::PreviewState::Conflict;
    state.preview.conflict_apps = vec!["HoldCam.exe".into()];
    let items = status_items(&state);
    assert_eq!(items[0].severity, StatusSeverity::Error);
    assert_eq!(items[0].title, "Last operation failed");
    let asleep = items
        .iter()
        .find(|item| item.title == "Camera asleep")
        .expect("asleep item");
    let action = asleep.action.as_ref().expect("wake action");
    assert_eq!(action.hit, Hit::Sleep);
    assert_eq!(action.label, "Wake camera");
    let conflict = items
        .iter()
        .find(|item| item.title == "Preview conflict")
        .expect("conflict item");
    assert!(conflict.detail.contains("HoldCam.exe"));
    assert!(
        conflict
            .action
            .as_ref()
            .is_some_and(|action| action.hit == Hit::OpenPreview)
    );
    let pending = items
        .iter()
        .find(|item| item.title == "Pending changes")
        .expect("pending changes item");
    assert!(pending.detail.contains("USB name"));
    assert!(!pending.detail.contains("usb.name"));
    assert!(items.iter().all(|item| item.title != "Unread leaves"
        && item.title != "Unread settings"
        && !item.detail.contains("unread")));
    assert!(
        items
            .windows(2)
            .all(|pair| pair[0].severity.rank() <= pair[1].severity.rank())
    );
}

#[test]
fn on_air_owner_and_preview_running_show_processes_and_stop_action() {
    let mut state = connected_state();
    state.on_air = true;
    state.on_air_apps = vec!["OBS Studio".into(), "Teams".into()];
    let items = status_items(&state);
    let held = items
        .iter()
        .find(|item| item.title == "Camera held by another application")
        .expect("on air item");
    assert!(held.detail.contains("OBS Studio, Teams"));

    state.preview.state = obsbot4windows_gui_core::preview::PreviewState::Running;
    let items = status_items(&state);
    let live = items
        .iter()
        .find(|item| item.title == "Preview live")
        .expect("preview live item");
    assert_eq!(
        live.action.as_ref().map(|action| action.hit),
        Some(Hit::PreviewStop)
    );
}

#[test]
fn last_command_result_and_in_flight_are_reported() {
    let mut state = connected_state();
    let command = UiCommand::Set {
        path: "image.brightness".into(),
        value: json!(70.0),
    };
    state.apply_command_started(&command);
    assert!(
        status_items(&state)
            .iter()
            .any(|item| item.title == "Command in flight" && item.detail.contains("Brightness"))
    );
    state.apply_command_finished(&command, Err("write refused".into()));
    let items = status_items(&state);
    let failed = items
        .iter()
        .find(|item| item.title == "Last command failed")
        .expect("failed command item");
    assert!(failed.detail.contains("Brightness"));
    assert!(failed.detail.contains("write refused"));
    state.apply_command_finished(&command, Ok(()));
    assert!(
        status_items(&state)
            .iter()
            .any(|item| item.title == "Last command ok")
    );
}

#[test]
fn restarting_camera_shows_countdown_and_clears_on_reconnect() {
    let mut state = connected_state();
    state.set_clock_ms(10_000);
    let field = state.field("usb.name").expect("usb.name field");
    assert!(field.warnings.iter().any(|warning| warning == "restart"));
    let _ = state.command_effect(UiCommand::Set {
        path: "usb.name".into(),
        value: json!("Studio"),
    });
    let items = status_items(&state);
    let restart = items
        .iter()
        .find(|item| item.title == "Camera restarting")
        .expect("restart item");
    assert!(restart.detail.contains("about 30 s"));
    assert!(state.restart_wait_active());
    let _ = state.restart_tick(15_000);
    assert_eq!(state.restart_remaining_ms(), Some(25_000));
    let mut unavailable = camera_state(false, false);
    unavailable.available = false;
    state.apply_state(&state.device_id.clone().unwrap(), 4, &unavailable);
    assert!(
        status_items(&state)
            .iter()
            .any(|item| item.title == "Camera unavailable" && item.detail.contains("restarted"))
    );
    state.apply_state(
        &state.device_id.clone().unwrap(),
        5,
        &camera_state(false, false),
    );
    assert!(!state.restart_wait_active());
    assert!(
        state
            .events
            .iter()
            .any(|event| event.message.contains("reconnected after restart"))
    );
}

#[test]
fn latest_check_report_gets_severity_and_run_action() {
    let mut state = connected_state();
    state.camera_check_report = Some(CameraCheckReport {
        check_id: 4,
        model: Some("tiny2lite".into()),
        name: Some("OBSBOT".into()),
        firmware: Some("6.2.5.3".into()),
        started_asleep: false,
        started_pose: None,
        final_pose: None,
        saved_tracking_mode: None,
        tracking_restored: None,
        cancelled: false,
        overall: CheckStatus::Fail,
        duration_ms: 4200,
        rows: vec![CameraCheckRow {
            id: "device".into(),
            label: "Device".into(),
            status: CheckStatus::Fail,
            detail: "missing".into(),
            duration_ms: 1,
        }],
    });
    let items = status_items(&state);
    let check = items
        .iter()
        .find(|item| item.title == "Camera check #4 fail")
        .expect("check item");
    assert_eq!(check.severity, StatusSeverity::Error);
    assert_eq!(
        check.action.as_ref().map(|action| action.hit),
        Some(Hit::DiagnosticsRunCheck)
    );
}

#[test]
fn events_carry_timestamp_and_kind_and_clear_on_device_switch() {
    let first = camera_device("A", "tiny2lite");
    let second = camera_device("B", "tiny2lite");
    let hello = HelloOk {
        protocol: 2,
        daemon: "1.5.0".into(),
        devices: vec![first.clone(), second.clone()],
        states: BTreeMap::from([
            (
                first.id.clone(),
                RevState {
                    rev: 1,
                    state: camera_state(false, false),
                },
            ),
            (
                second.id.clone(),
                RevState {
                    rev: 2,
                    state: camera_state(false, false),
                },
            ),
        ]),
    };
    let mut state = State::new(false);
    state.apply_hello(&hello);
    state.set_clock_ms(2500);
    state.record_shell_event("custom shell event");
    let event = state.events.last().expect("event");
    assert_eq!(event.timestamp_ms, 2500);
    assert_eq!(event.kind, "event");
    assert!(event.line().contains("2500 event custom shell event"));
    state.select_device(&second.id);
    assert!(state.events.is_empty());
}

#[test]
fn unsupported_model_and_reidentifying_device_are_flagged() {
    let mut state = connected_state();
    for device in &mut state.devices {
        device.model = "unknown".into();
        device.support = Support::Unsupported;
    }
    let devices = state.devices.clone();
    state.apply_devices(&devices);
    let items = status_items(&state);
    assert!(
        items
            .iter()
            .any(|item| item.title == "Unsupported camera model")
    );
    for device in &mut state.devices {
        device.replaced_by = Some("sn:new".into());
    }
    let devices = state.devices.clone();
    state.apply_devices(&devices);
    let items = status_items(&state);
    assert!(
        items
            .iter()
            .any(|item| item.title == "Camera re-identifying")
    );
}
