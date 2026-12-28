use obsbot_proto::description::Description;
use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState, Support, Usb};
use obsbot4windows_gui_core::model::State;
use obsbot4windows_gui_core::shell::{
    CloseLifecycle, CloseStep, DiagnosticsData, TrayIconState, WindowPlacement, sanitized_report,
    startup_command, tray_state,
};
use serde_json::json;
use std::collections::BTreeMap;

fn camera_device(serial: &str) -> Device {
    let description: Description = obsbot_device::models::tiny2lite::description::description();
    Device {
        id: format!("sn:{serial}"),
        name: format!("OBSBOT Tiny 2 Lite {serial}"),
        model: "tiny2lite".into(),
        support: Support::Tested,
        serial: Some(serial.into()),
        firmware: Some("6.2.5.3".into()),
        video_node: Some("SECRET-VIDEO-NODE".into()),
        available: true,
        replaced_by: None,
        leased_by: None,
        usb: Usb {
            vendor: "3564".into(),
            product: "fef9".into(),
            product_name: Some("OBSBOT Tiny 2 Lite".into()),
            bcd_device: "0510".into(),
            path: "SECRET-PORT".into(),
            serial_present: true,
            interfaces: vec!["0e".into()],
            extension_units: Vec::new(),
        },
        description,
    }
}

fn camera_state(asleep: bool, on_air: bool, mode: &str) -> ProtoState {
    let mut state = ProtoState::new(true);
    state.set("available", json!(true));
    state.set("asleep", json!(asleep));
    state.set("on_air.active", json!(on_air));
    state.set("on_air.apps", json!([]));
    state.set("tracking.mode", json!(mode));
    state.set(
        "presets",
        json!([
            {"slot": 1, "name": "Desk"},
            {"slot": 0, "name": ""}
        ]),
    );
    state
}

fn shell_state(asleep: bool, on_air: bool, mode: &str) -> State {
    let device = camera_device("SECRET-42");
    let hello = HelloOk {
        protocol: 2,
        daemon: "1.5.0".into(),
        devices: vec![device.clone()],
        states: BTreeMap::from([(
            device.id.clone(),
            RevState {
                rev: 7,
                state: camera_state(asleep, on_air, mode),
            },
        )]),
    };
    let mut state = State::new(false);
    state.apply_hello(&hello);
    state
}

#[test]
fn tray_state_reflects_sleep_on_air_modes_and_presets() {
    let mut state = shell_state(true, false, "static");
    let view = tray_state(&state);
    assert_eq!(view.status, "Asleep");
    assert_eq!(view.wake_action, "wake");
    assert_eq!(view.wake_label, "Wake");
    assert!(view.action_enabled);
    assert_eq!(view.icon_state, TrayIconState::Asleep);
    assert!(view.tracking_modes.is_empty());
    assert!(view.presets.is_empty());

    state.apply_state(
        &state.device_id.clone().unwrap(),
        8,
        &camera_state(false, true, "normal"),
    );
    let view = tray_state(&state);
    assert_eq!(view.status, "On air");
    assert_eq!(view.wake_action, "sleep");
    assert_eq!(view.wake_label, "Sleep");
    assert_eq!(view.icon_state, TrayIconState::OnAir);
    assert!(
        view.tooltip
            .starts_with("OBSBot4Windows · OBSBOT Tiny 2 Lite SECRET-42")
    );
    assert!(
        view.tracking_modes
            .iter()
            .any(|mode| mode.key == "normal" && mode.active)
    );
    assert!(
        view.tracking_modes
            .iter()
            .any(|mode| mode.key == "static" && !mode.active)
    );
    assert_eq!(
        view.presets
            .iter()
            .map(|preset| preset.label.clone())
            .collect::<Vec<_>>(),
        vec!["Preset 1".to_string(), "Preset 2: Desk".to_string()]
    );
    assert!(view.stop_tracking_enabled);

    state.tray_error = Some("wake refused".into());
    let view = tray_state(&state);
    assert_eq!(view.status, "Error");
    assert_eq!(view.icon_state, TrayIconState::Error);
    assert!(view.tooltip.contains("wake refused"));

    let disconnected = State::new(false);
    let view = tray_state(&disconnected);
    assert_eq!(view.status, "Disconnected");
    assert_eq!(view.icon_state, TrayIconState::Disconnected);
    assert!(!view.action_enabled);
    assert!(view.device_id.is_none());
}

#[test]
fn sanitized_report_drops_identities_and_keeps_usb_facts() {
    let text = sanitized_report(&[camera_device("SECRET-123")]);
    assert!(text.contains("\"model\": \"tiny2lite\""));
    assert!(text.contains("\"vendor\": \"3564\""));
    assert!(text.contains("\"firmware\": \"6.2.5.3\""));
    assert!(!text.contains("SECRET-123"));
    assert!(!text.contains("\"id\":"));
    assert!(!text.contains("\"name\":"));
    assert!(!text.contains("\"serial\":"));
    assert!(!text.contains("OBSBOT Tiny 2 Lite"));
    assert!(!text.contains("product_name"));
    assert!(!text.contains("SECRET-PORT"));
    assert!(!text.contains("SECRET-VIDEO-NODE"));
    assert!(!text.contains("\"video_node\":"));
    assert!(text.contains("\"video_node_present\": true"));
}

#[test]
fn window_placement_round_trips_and_clamps_to_every_work_area() {
    let placement = WindowPlacement::default();
    let encoded = placement.encode();
    assert_eq!(WindowPlacement::decode(&encoded), placement);
    assert_eq!(
        WindowPlacement::decode("not json"),
        WindowPlacement::default()
    );

    let full_hd = placement.clamped((0.0, 0.0), (1920.0, 1040.0));
    assert_eq!((full_hd.width, full_hd.height), (1180.0, 820.0));
    assert_eq!((full_hd.x, full_hd.y), (80.0, 60.0));

    let scaled_200 = placement.clamped((0.0, 0.0), (960.0, 520.0));
    assert_eq!((scaled_200.width, scaled_200.height), (928.0, 472.0));

    let scaled_150 = placement.clamped((0.0, 0.0), (910.6666667, 480.0));
    assert!(scaled_150.width <= 878.7);
    assert_eq!(scaled_150.height, 432.0);

    let tiny = placement.clamped((0.0, 0.0), (500.0, 300.0));
    assert_eq!((tiny.width, tiny.height), (640.0, 420.0));

    let oversized = WindowPlacement {
        width: 2000.0,
        height: 1400.0,
        ..placement
    }
    .clamped((0.0, 0.0), (1920.0, 1040.0));
    assert_eq!((oversized.width, oversized.height), (1888.0, 992.0));

    let offscreen = WindowPlacement {
        x: 5000.0,
        y: -300.0,
        ..WindowPlacement::default()
    }
    .clamped((100.0, 50.0), (1920.0, 1040.0));
    assert!(offscreen.x >= 100.0 && offscreen.y >= 50.0);
    assert!(offscreen.x + offscreen.width + 32.0 <= 100.0 + 1920.0 + 0.5);
    assert!(offscreen.y + offscreen.height + 48.0 <= 50.0 + 1040.0 + 0.5);
}

#[test]
fn startup_command_quotes_the_executable_and_requests_minimized() {
    let command = startup_command(r"C:\Program Files\OBSBot4Windows\obsbot4windows-gui-native.exe");
    assert_eq!(
        command,
        r#""C:\Program Files\OBSBot4Windows\obsbot4windows-gui-native.exe" --minimized"#
    );
}

#[test]
fn close_lifecycle_notices_once_and_exits_when_quitting() {
    let mut lifecycle = CloseLifecycle::default();
    assert_eq!(
        lifecycle.request_close(),
        CloseStep::Hide { first_notice: true }
    );
    assert!(lifecycle.notice_shown());
    assert_eq!(
        lifecycle.request_close(),
        CloseStep::Hide {
            first_notice: false
        }
    );
    lifecycle.begin_quit();
    assert!(lifecycle.is_quitting());
    assert_eq!(lifecycle.request_close(), CloseStep::Exit);
}

#[test]
fn diagnostics_links_and_data_are_limited_to_project_urls() {
    let data = DiagnosticsData::default();
    assert_eq!(data.links().len(), 3);
    assert_eq!(data.link(0), Some(data.readme_url.as_str()));
    assert_eq!(data.link(1), Some(data.limitations_url.as_str()));
    assert_eq!(data.link(2), Some(data.releases_url.as_str()));
    assert!(data.link(3).is_none());
    for (_, link) in data.links() {
        assert!(DiagnosticsData::allowed_link(link));
    }
    assert!(!DiagnosticsData::allowed_link("https://example.com"));
    assert!(!DiagnosticsData::allowed_link("file:///C:/Windows"));
}
