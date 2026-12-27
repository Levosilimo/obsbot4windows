use obsbot4windows_gui_bridge::{BridgeEvent, DesktopBridge, watch_endpoint};
use obsbot4windows_gui_core::model::{Hit, RectF, State, UiCommand};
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
