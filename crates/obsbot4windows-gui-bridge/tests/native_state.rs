use obsbot4windows_gui_bridge::{BridgeEvent, DesktopBridge, watch_endpoint};
use obsbot4windows_gui_core::model::{Effect, Hit, RectF, State, UiCommand};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn endpoint(name: &str) -> PathBuf {
    #[cfg(unix)]
    {
        let dir =
            std::env::temp_dir().join(format!("o4w-native-state-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test directory");
        dir.join("obsbot4windows.sock")
    }
    #[cfg(windows)]
    {
        PathBuf::from(format!(
            r"\\.\pipe\o4w-native-state-{name}-{}",
            std::process::id()
        ))
    }
}

fn cleanup(path: &Path) {
    #[cfg(unix)]
    {
        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    #[cfg(windows)]
    let _ = path;
}

fn wait_for(
    state: &mut State,
    bridge: &DesktopBridge,
    device: &str,
    label: &str,
    check: impl Fn(&State) -> bool,
) {
    let until = Instant::now() + Duration::from_secs(8);
    loop {
        let reply = bridge.get(device, None).expect("get state");
        state.apply_state(device, reply.rev, &reply.state);
        if check(state) {
            return;
        }
        assert!(Instant::now() < until, "timed out waiting for {label}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn send_set(
    state: &mut State,
    bridge: &DesktopBridge,
    device: &str,
    path: &str,
    value: serde_json::Value,
) {
    let command = UiCommand::Set {
        path: path.into(),
        value: value.clone(),
    };
    state.apply_command_started(&command);
    let result = bridge
        .set(device, path, value)
        .map(|reply| reply.state.map(|state| (reply.rev, state)))
        .map_err(|error| error.to_string());
    match result {
        Ok(state_update) => {
            if let Some((rev, proto_state)) = state_update {
                state.apply_state(device, rev, &proto_state);
            }
            state.apply_command_finished(&command, Ok(()));
        }
        Err(message) => state.apply_command_finished(&command, Err(message)),
    }
}

fn send_act(
    state: &mut State,
    bridge: &DesktopBridge,
    device: &str,
    action: &str,
    params: serde_json::Value,
) {
    let command = UiCommand::Act {
        action: action.into(),
        params: params.clone(),
    };
    state.apply_command_started(&command);
    let result = bridge
        .act(device, action, params)
        .map(|reply| reply.state.map(|state| (reply.rev, state)))
        .map_err(|error| error.to_string());
    match result {
        Ok(state_update) => {
            if let Some((rev, proto_state)) = state_update {
                state.apply_state(device, rev, &proto_state);
            }
            state.apply_command_finished(&command, Ok(()));
        }
        Err(message) => state.apply_command_finished(&command, Err(message)),
    }
}

fn command(effects: &[Effect]) -> Option<UiCommand> {
    effects.iter().find_map(|effect| match effect {
        Effect::Command(command) => Some(command.clone()),
        _ => None,
    })
}

fn send_ui_command(
    state: &mut State,
    bridge: &DesktopBridge,
    device: &str,
    effects: &[Effect],
) -> UiCommand {
    let command = command(effects).expect("ui command");
    state.apply_command_started(&command);
    let result = match &command {
        UiCommand::Set { path, value } => bridge
            .set(device, path, value.clone())
            .map(|reply| reply.state.map(|proto| (reply.rev, proto)))
            .map_err(|error| error.to_string()),
        UiCommand::Act { action, params } => bridge
            .act(device, action, params.clone())
            .map(|reply| reply.state.map(|proto| (reply.rev, proto)))
            .map_err(|error| error.to_string()),
        other => {
            state.apply_command_finished(&command, Ok(()));
            panic!("unsupported ui command in test: {other:?}");
        }
    };
    match result {
        Ok(state_update) => {
            if let Some((rev, proto)) = state_update {
                state.apply_state(device, rev, &proto);
            }
            state.apply_command_finished(&command, Ok(()));
        }
        Err(message) => state.apply_command_finished(&command, Err(message)),
    }
    command
}

fn panel_with_setting(state: &State, path: &str) -> usize {
    state
        .panels
        .iter()
        .position(|panel| panel.settings.iter().any(|item| item == path))
        .expect("panel with setting")
}

fn panel_with_action(state: &State, action: &str) -> usize {
    state
        .panels
        .iter()
        .position(|panel| panel.actions.iter().any(|item| item == action))
        .expect("panel with action")
}

#[test]
fn native_gui_fake_daemon_drives_panel_controls_and_readback() {
    let path = endpoint("panels");
    let bridge =
        DesktopBridge::new(path.clone(), Some(vec!["fake-a".into()])).expect("start fake daemon");
    let hello = bridge.hello().expect("hello");
    let device = hello
        .devices
        .iter()
        .find(|device| device.model == "fake-a")
        .expect("fake-a device");
    let device_id = device.id.clone();
    let mut state = State::new(false);
    state.apply_hello(&hello);
    let reply = bridge.get(&device_id, None).expect("get initial state");
    state.apply_state(&device_id, reply.rev, &reply.state);
    assert_eq!(
        state
            .field("image.brightness")
            .and_then(|field| field.number()),
        Some(50.0)
    );

    let image = panel_with_setting(&state, "image.brightness");
    state.apply_panel_hit(Hit::Nav(image));
    let brightness = state
        .panel_setting_paths
        .iter()
        .position(|item| item == "image.brightness")
        .expect("brightness row");
    let _ = state.apply_panel_hit(Hit::FieldStep(brightness, 1));
    assert_eq!(
        state
            .field_draft("image.brightness")
            .and_then(|value| value.as_f64()),
        Some(51.0)
    );
    let effects = state.apply_panel_hit(Hit::FieldApply(brightness));
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    wait_for(
        &mut state,
        &bridge,
        &device_id,
        "panel brightness readback",
        |state| {
            state
                .field("image.brightness")
                .and_then(|field| field.number())
                == Some(51.0)
                && !state.pending.contains("image.brightness")
        },
    );
    assert!(state.field_draft("image.brightness").is_none());

    let mirror = state
        .panel_setting_paths
        .iter()
        .position(|item| item == "image.mirror")
        .expect("mirror row");
    let effects = state.apply_panel_hit(Hit::FieldToggle(mirror));
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    wait_for(
        &mut state,
        &bridge,
        &device_id,
        "mirror readback",
        |state| {
            state
                .field("image.mirror")
                .and_then(|field| field.boolean())
                == Some(true)
        },
    );

    let audio = panel_with_setting(&state, "audio.noise_reduction");
    state.apply_panel_hit(Hit::Nav(audio));
    let noise = state
        .panel_setting_paths
        .iter()
        .position(|item| item == "audio.noise_reduction")
        .expect("noise row");
    let field = state.field("audio.noise_reduction").unwrap().clone();
    let medium = field
        .allowed_values()
        .iter()
        .position(|value| value == "medium")
        .expect("medium value");
    let effects = state.apply_panel_hit(Hit::FieldChoice(noise, medium));
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    wait_for(
        &mut state,
        &bridge,
        &device_id,
        "noise reduction readback",
        |state| {
            state
                .field("audio.noise_reduction")
                .and_then(|field| field.text_value())
                == Some("medium")
        },
    );

    let sleep_panel = panel_with_action(&state, "sleep");
    state.apply_panel_hit(Hit::Nav(sleep_panel));
    let sleep = state
        .panel_action_names
        .iter()
        .position(|item| item == "sleep")
        .expect("sleep action");
    let effects = state.apply_panel_hit(Hit::ActionRun(sleep));
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    wait_for(&mut state, &bridge, &device_id, "sleep state", |state| {
        state.asleep
    });
    assert!(state.field_disable_reason("zoom.field_of_view").is_some());

    let wake = state
        .panel_action_names
        .iter()
        .position(|item| item == "wake")
        .expect("wake action");
    let effects = state.apply_panel_hit(Hit::ActionRun(wake));
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    wait_for(&mut state, &bridge, &device_id, "wake state", |state| {
        !state.asleep
    });

    bridge.stop_embedded();
    drop(bridge);
    cleanup(&path);
}

#[test]
fn native_gui_state_follows_daemon_state_and_live_pose() {
    let path = endpoint("pose");
    let bridge =
        DesktopBridge::new(path.clone(), Some(vec!["fake-a".into()])).expect("start fake daemon");
    let watch_stop = Arc::new(AtomicBool::new(false));
    let watch_path = path.clone();
    let watch_flag = Arc::clone(&watch_stop);
    let watcher = std::thread::spawn(move || {
        watch_endpoint(watch_path, watch_flag, |_| {});
    });
    std::thread::sleep(Duration::from_millis(200));
    let hello = bridge.hello().expect("hello");
    let mut state = State::new(false);
    state.apply_hello(&hello);
    let device = hello
        .devices
        .iter()
        .find(|device| device.model == "fake-a")
        .expect("fake-a device");
    let device_id = device.id.clone();
    assert_eq!(state.device_id.as_deref(), Some(device_id.as_str()));
    assert_eq!(state.connection_label(), "Connected");
    assert_eq!(
        state.field("image.brightness").and_then(|f| f.number()),
        Some(50.0)
    );
    assert!(state.field("gimbal.pan").is_some());
    assert!(state.field("gimbal.tilt").is_some());
    assert!(state.field_disable_reason("image.frame_rate").is_some());

    let reply = bridge.get(&device_id, None).expect("get");
    state.apply_state(&device_id, reply.rev, &reply.state);
    let pan0 = state.pan.unwrap_or(0.0);
    let tilt0 = state.tilt.unwrap_or(0.0);
    assert!(state.tracking_modes.iter().any(|mode| mode == "static"));
    assert!(state.action("gimbal.move").is_some());

    send_act(
        &mut state,
        &bridge,
        &device_id,
        "gimbal.move",
        json!({"pan": 30, "tilt": -10}),
    );
    wait_for(&mut state, &bridge, &device_id, "live pose", |state| {
        state.pan.is_some_and(|pan| (pan - 30.0).abs() < 0.6)
            && state.tilt.is_some_and(|tilt| (tilt + 10.0).abs() < 0.6)
    });
    assert!((state.pan.unwrap_or(0.0) - 30.0).abs() < 0.6);
    assert!((state.tilt.unwrap_or(0.0) + 10.0).abs() < 0.6);
    assert!(state.error.is_none(), "{:?}", state.error);
    let _ = (pan0, tilt0);

    let index = state
        .tracking_modes
        .iter()
        .position(|mode| mode == "static")
        .expect("static mode");
    let rect = RectF::new(0.0, 0.0, 100.0, 30.0);
    state.hits.clear();
    state.hits.push((Hit::TrackingMode(index), rect));
    send_set(
        &mut state,
        &bridge,
        &device_id,
        "tracking.mode",
        json!("static"),
    );
    wait_for(&mut state, &bridge, &device_id, "tracking mode", |state| {
        state.tracking.as_deref() == Some("static")
    });

    send_set(
        &mut state,
        &bridge,
        &device_id,
        "image.brightness",
        json!(70),
    );
    wait_for(
        &mut state,
        &bridge,
        &device_id,
        "brightness readback",
        |state| {
            state.field("image.brightness").and_then(|f| f.number()) == Some(70.0)
                && !state.pending.contains("image.brightness")
        },
    );
    assert!(state.fields.contains_key("image.brightness"));
    assert!(!state.brightness_dirty() || state.brightness_value() == Some(70.0));

    let command = UiCommand::Set {
        path: "exposure.time".into(),
        value: json!(123),
    };
    state.apply_command_started(&command);
    let error = bridge.set(&device_id, "exposure.time", json!(123)).err();
    assert!(error.is_some());
    let message = error.unwrap().to_string();
    state.apply_command_finished(&command, Err(message));
    assert!(
        state
            .error
            .as_deref()
            .unwrap_or("")
            .contains("exposure.time")
    );
    assert!(state.error.as_deref().unwrap_or("").contains("failed"));

    send_act(&mut state, &bridge, &device_id, "sleep", json!({}));
    wait_for(&mut state, &bridge, &device_id, "asleep", |state| {
        state.asleep
    });
    assert!(state.field_disable_reason("zoom.field_of_view").is_some());
    send_act(&mut state, &bridge, &device_id, "wake", json!({}));
    wait_for(&mut state, &bridge, &device_id, "awake", |state| {
        !state.asleep
    });
    assert!(rect.contains(10.0, 10.0));
    watch_stop.store(true, Ordering::SeqCst);
    let _ = watcher.join();
    bridge.stop_embedded();
    drop(bridge);
    cleanup(&path);
}

#[test]
fn native_gui_disconnect_clears_stale_state() {
    let path = endpoint("disconnect");
    let bridge =
        DesktopBridge::new(path.clone(), Some(vec!["fake-a".into()])).expect("start fake daemon");
    let hello = bridge.hello().expect("hello");
    let mut state = State::new(false);
    state.apply_hello(&hello);
    assert!(state.device_id.is_some());
    assert!(state.field("image.brightness").is_some());
    let event = BridgeEvent::Disconnected {
        message: "daemon stopped".into(),
    };
    let BridgeEvent::Disconnected { message } = event else {
        unreachable!();
    };
    state.disconnected(&message);
    assert_eq!(state.connection_label(), "Disconnected");
    assert!(state.device_id.is_none());
    assert!(state.field("image.brightness").is_none());
    assert!(state.pan.is_none());
    assert!(state.action("wake").is_none());
    assert_eq!(state.fields.len(), 0);
    bridge.stop_embedded();
    drop(bridge);
    cleanup(&path);
}

#[test]
fn native_gui_camera_check_runs_against_fake_daemon_and_restores_pose() {
    let path = endpoint("check");
    let bridge =
        DesktopBridge::new(path.clone(), Some(vec!["fake-a".into()])).expect("start fake daemon");
    let hello = bridge.hello().expect("hello");
    let mut state = State::new(false);
    state.apply_hello(&hello);
    let device = hello
        .devices
        .iter()
        .find(|device| device.model == "fake-a")
        .expect("fake-a device");
    let device_id = device.id.clone();
    let reply = bridge.get(&device_id, None).expect("get");
    state.apply_state(&device_id, reply.rev, &reply.state);
    state.preview.available = false;

    send_act(
        &mut state,
        &bridge,
        &device_id,
        "gimbal.move",
        json!({"pan": 25, "tilt": -10}),
    );
    wait_for(&mut state, &bridge, &device_id, "starting pose", |state| {
        state.pan.is_some_and(|pan| (pan - 25.0).abs() < 0.8)
            && state.tilt.is_some_and(|tilt| (tilt + 10.0).abs() < 0.8)
    });
    let started_pan = state.pan.unwrap();
    let started_tilt = state.tilt.unwrap();

    state.set_clock_ms(1_000);
    let mut effects = state.apply_panel_hit(Hit::DiagnosticsRunCheck);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.modal.is_some());
    effects = state.apply_panel_hit(Hit::ModalConfirm);
    assert!(state.camera_check_active());
    let mut now = 1_000;
    for _ in 0..80 {
        if !state.camera_check_active() {
            break;
        }
        if let Some(cmd) = command(&effects) {
            send_ui_command(&mut state, &bridge, &device_id, &effects);
            effects = state.take_pending_effects();
            now += 50;
            match &cmd {
                UiCommand::Act { action, params } if action == "gimbal.move" => {
                    let pan = params["pan"].as_f64().unwrap();
                    let tilt = params["tilt"].as_f64().unwrap();
                    wait_for(
                        &mut state,
                        &bridge,
                        &device_id,
                        "gimbal pose settle",
                        |state| {
                            state
                                .pan
                                .is_some_and(|value| (value - pan as f32).abs() < 0.8)
                                && state
                                    .tilt
                                    .is_some_and(|value| (value - tilt as f32).abs() < 0.8)
                        },
                    );
                }
                _ => {}
            }
            continue;
        }
        now += 100;
        effects = state.camera_check_tick(now);
        effects.extend(state.take_pending_effects());
    }
    assert!(!state.camera_check_active(), "check did not finish");
    let report = state.camera_check_report().expect("camera check report");
    assert_eq!(
        report.overall,
        obsbot4windows_gui_core::camera_check::CheckStatus::Pass,
        "{report:?}"
    );
    assert!(report.rows[4].status == obsbot4windows_gui_core::camera_check::CheckStatus::Skip);
    assert!(report.rows[6].status == obsbot4windows_gui_core::camera_check::CheckStatus::Pass);
    assert!(report.rows[7].status == obsbot4windows_gui_core::camera_check::CheckStatus::Pass);
    assert!(report.rows[8].status == obsbot4windows_gui_core::camera_check::CheckStatus::Pass);
    assert!(report.final_pose.is_some());
    assert!((state.pan.unwrap() - started_pan).abs() < 0.8);
    assert!((state.tilt.unwrap() - started_tilt).abs() < 0.8);
    assert!(state.field("gimbal.pan").is_some());
    bridge.stop_embedded();
    drop(bridge);
    cleanup(&path);
}

#[test]
fn native_gui_cards_drive_presets_and_views_against_fake_daemon() {
    use obsbot4windows_gui_core::preset_cards::data::{find_card, parse_cards};
    use obsbot4windows_gui_core::preset_cards::{CardKind, CardOutcomeStatus};

    let path = endpoint("cards");
    let bridge =
        DesktopBridge::new(path.clone(), Some(vec!["fake-a".into()])).expect("start fake daemon");
    let hello = bridge.hello().expect("hello");
    let device_id = hello
        .devices
        .iter()
        .find(|device| device.model == "fake-a")
        .expect("fake-a device")
        .id
        .clone();
    let mut state = State::new(false);
    state.apply_hello(&hello);
    let reply = bridge.get(&device_id, None).expect("get initial state");
    state.apply_state(&device_id, reply.rev, &reply.state);
    let initial_preset = parse_cards(&state, CardKind::Preset).cards.len();

    state.set_clock_ms(1000);
    let _ = state.activate_hit(Hit::CardSaveCurrent(CardKind::Preset));
    state.set_editor_text("Bridge".into());
    state.editor_commit();
    let effects = state.activate_hit(Hit::ModalConfirm);
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Saved)
    );
    let preset = parse_cards(&state, CardKind::Preset).cards;
    assert_eq!(preset.len(), initial_preset + 1);
    let slot = preset
        .iter()
        .find(|card| card.name == "Bridge")
        .expect("saved preset")
        .key;

    state.set_clock_ms(2000);
    let effects = state.activate_hit(Hit::CardRecall(CardKind::Preset, slot));
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    assert!(state.card_recall_active());
    state.set_clock_ms(2900);
    let _ = state.card_recall_tick(2900);
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Reached)
    );

    state.set_clock_ms(3000);
    let _ = state.activate_hit(Hit::CardRename(CardKind::Preset, slot));
    state.set_editor_text("Bridge Renamed".into());
    state.editor_commit();
    let effects = state.activate_hit(Hit::ModalConfirm);
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Renamed)
    );
    assert_eq!(
        find_card(&state, CardKind::Preset, slot)
            .expect("renamed preset")
            .name,
        "Bridge Renamed"
    );

    state.set_clock_ms(4000);
    let _ = state.activate_hit(Hit::CardSaveCurrent(CardKind::View));
    state.set_editor_text("Bridge View".into());
    state.editor_commit();
    let effects = state.activate_hit(Hit::ModalConfirm);
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Saved)
    );
    let view = state
        .last_card_outcome
        .as_ref()
        .and_then(|outcome| outcome.key)
        .expect("view id");
    let saved_view = find_card(&state, CardKind::View, view).expect("saved view");
    assert_eq!(saved_view.name, "Bridge View");
    assert!(saved_view.pose.is_some());

    state.set_clock_ms(5000);
    let effects = state.activate_hit(Hit::CardRecall(CardKind::View, view));
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    state.set_clock_ms(5900);
    let _ = state.card_recall_tick(5900);
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Reached)
    );

    state.set_clock_ms(6000);
    let _ = state.activate_hit(Hit::CardDelete(CardKind::View, view));
    let effects = state.activate_hit(Hit::ModalConfirm);
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Deleted)
    );
    let _ = state.activate_hit(Hit::CardRecall(CardKind::View, view));
    assert!(
        state
            .error
            .as_deref()
            .unwrap_or("")
            .contains("no longer available")
    );
    let _ = state.activate_hit(Hit::CardDelete(CardKind::Preset, slot));
    let effects = state.activate_hit(Hit::ModalConfirm);
    send_ui_command(&mut state, &bridge, &device_id, &effects);
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Deleted)
    );
    let _ = bridge;
    cleanup(&path);
}

#[test]
fn native_gui_support_bundle_exports_from_fake_daemon_state() {
    use obsbot4windows_gui_core::support::support_bundle_files;

    let path = endpoint("support");
    let bridge =
        DesktopBridge::new(path.clone(), Some(vec!["fake-a".into()])).expect("start fake daemon");
    let hello = bridge.hello().expect("hello");
    let device_id = hello
        .devices
        .iter()
        .find(|device| device.model == "fake-a")
        .expect("fake-a device")
        .id
        .clone();
    let mut state = State::new(false);
    state.apply_hello(&hello);
    let reply = bridge.get(&device_id, None).expect("get initial state");
    state.apply_state(&device_id, reply.rev, &reply.state);
    state.diagnostics.version = "1.5.0".into();
    state.diagnostics.log_tail = "log tail line".into();
    state.set_clock_ms(1234);
    state.record_shell_event("support probe");

    let effects = state.activate_hit(Hit::ExportSupportBundle);
    assert!(effects.contains(&Effect::ExportSupportBundle));
    let files = support_bundle_files(&state, 4242);
    let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "manifest.json",
            "device-report.json",
            "state-snapshot.json",
            "camera-check.json",
            "events.log",
            "app-log-tail.txt"
        ]
    );
    let manifest: serde_json::Value =
        serde_json::from_str(&files[0].content).expect("manifest json");
    assert_eq!(manifest["app_version"], json!("1.5.0"));
    assert_eq!(manifest["model"], json!("fake-a"));
    assert_eq!(manifest["created_at_ms"], json!(4242));
    assert_eq!(manifest["include_user_names"], json!(false));
    assert!(files[4].content.contains("support probe"));
    assert!(!files[1].content.contains("fake-a-"));
    let _ = bridge;
    cleanup(&path);
}

#[test]
fn native_gui_fake_tiny2lite_model_allows_profile_export_and_import_preview() {
    use obsbot4windows_gui_core::profile::{ImportPhase, parse_profile};

    let path = endpoint("tinyprofile");
    let bridge = DesktopBridge::new(path.clone(), Some(vec!["tiny2lite".into()]))
        .expect("start fake tiny2lite daemon");
    let hello = bridge.hello().expect("hello");
    let device = hello
        .devices
        .iter()
        .find(|device| device.model == "tiny2lite")
        .expect("fake tiny2lite device");
    let device_id = device.id.clone();
    let mut state = State::new(false);
    state.apply_hello(&hello);
    let reply = bridge.get(&device_id, None).expect("get initial state");
    state.apply_state(&device_id, reply.rev, &reply.state);
    assert_eq!(state.device_model(), Some("tiny2lite"));
    assert_eq!(
        state
            .field("image.brightness")
            .and_then(|field| field.number()),
        Some(50.0)
    );

    let exported = state.profile_export_json().expect("export profile");
    let mut profile = parse_profile(&exported).expect("parse exported profile");
    assert_eq!(profile.model, "tiny2lite");
    assert_eq!(profile.settings.get("image.brightness"), Some(&json!(50)));
    profile
        .settings
        .insert("image.brightness".into(), json!(60));
    let import_text = serde_json::to_string(&profile).expect("serialize profile");
    state.begin_profile_import(&import_text, "bridge-profile.json");
    let modal = state.profile_modal().expect("profile import preview");
    assert_eq!(modal.phase, ImportPhase::Preview);
    assert_eq!(modal.plan.model, "tiny2lite");
    assert_eq!(modal.plan.changes.len(), 1);
    assert_eq!(modal.plan.changes[0].path, "image.brightness");
    assert_eq!(modal.plan.changes[0].new, json!(60));
    assert!(state.hit_disabled_reason(Hit::ProfileApply).is_none());
    let _ = bridge;
    cleanup(&path);
}
