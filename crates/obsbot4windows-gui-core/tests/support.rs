use obsbot_proto::description::{Description, Support, Usb};
use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState};
use obsbot4windows_gui_core::camera_check::{CameraCheckReport, CameraCheckRow, CheckStatus};
use obsbot4windows_gui_core::model::{Effect, Hit, State};
use obsbot4windows_gui_core::support::{
    SUPPORT_BUNDLE_SCHEMA_VERSION, build_support_bundle, support_bundle_files,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use zip::ZipArchive;

fn camera_device() -> Device {
    let description: Description = obsbot_device::models::tiny2lite::description::description();
    Device {
        id: "sn:SECRET-123".into(),
        name: "OBSBOT Tiny 2 Lite SECRET-123".into(),
        model: "tiny2lite".into(),
        support: Support::Tested,
        serial: Some("SECRET-123".into()),
        firmware: Some("6.2.5.3".into()),
        video_node: Some("SECRET-VIDEO-NODE".into()),
        available: true,
        replaced_by: None,
        leased_by: None,
        usb: Usb {
            vendor: "3564".into(),
            product: "fef9".into(),
            product_name: Some("SECRET PRODUCT NAME".into()),
            bcd_device: "0510".into(),
            path: "SECRET-PORT".into(),
            serial_present: true,
            interfaces: vec!["0e".into()],
            extension_units: Vec::new(),
        },
        description,
    }
}

fn camera_state() -> ProtoState {
    let mut state = ProtoState::new(true);
    state.set("asleep", json!(false));
    state.set("on_air.active", json!(false));
    state.set("on_air.apps", json!([]));
    state.set("tracking.mode", json!("static"));
    state.set("presets", json!([{"slot": 0, "name": "SECRET PRESET"}]));
    state.set("views", json!([{"id": 3, "name": "SECRET VIEW"}]));
    state
}

fn support_state() -> State {
    let device = camera_device();
    let hello = HelloOk {
        protocol: 2,
        daemon: "1.5.0".into(),
        devices: vec![device.clone()],
        states: BTreeMap::from([(
            device.id.clone(),
            RevState {
                rev: 7,
                state: camera_state(),
            },
        )]),
    };
    let mut state = State::new(false);
    state.apply_hello(&hello);
    state.diagnostics.version = "1.5.0".into();
    state.diagnostics.log_tail = (0..250)
        .map(|line| {
            if line == 248 {
                "C:\\Users\\<redacted>\\already.json C:\\Users\\Alice\\profile.json /home/Alice/notes"
                    .to_string()
            } else if line == 249 {
                "command do preset.save {\"name\":\"OLD PRESET\",\"slot\":0} ok C:\\Users\\Alice\\second.json SECRET PRESET SECRET-123 SECRET PRODUCT NAME"
                    .to_string()
            } else {
                format!("log line {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    state.error = Some("failed saving SECRET PRESET".into());
    state.set_clock_ms(5000);
    state.record_shell_event("saved SECRET PRESET and SECRET VIEW");
    state.camera_check_report = Some(CameraCheckReport {
        check_id: 2,
        model: Some("tiny2lite".into()),
        name: Some("OBSBOT Tiny 2 Lite SECRET-123".into()),
        firmware: Some("6.2.5.3".into()),
        started_asleep: false,
        started_pose: None,
        final_pose: None,
        saved_tracking_mode: None,
        tracking_restored: None,
        cancelled: false,
        overall: CheckStatus::Pass,
        duration_ms: 3000,
        rows: vec![CameraCheckRow {
            id: "device".into(),
            label: "Device".into(),
            status: CheckStatus::Pass,
            detail: "SECRET PRODUCT NAME ok".into(),
            duration_ms: 1,
        }],
    });
    state
}

#[test]
fn support_bundle_files_have_manifest_and_redacted_content() {
    let state = support_state();
    let files = support_bundle_files(&state, 123456);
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
    let manifest: Value = serde_json::from_str(&files[0].content).expect("manifest json");
    assert_eq!(
        manifest["schema_version"],
        json!(SUPPORT_BUNDLE_SCHEMA_VERSION)
    );
    assert_eq!(manifest["app_version"], json!("1.5.0"));
    assert_eq!(manifest["created_at_ms"], json!(123456));
    assert_eq!(manifest["model"], json!("tiny2lite"));
    assert_eq!(manifest["firmware"], json!("6.2.5.3"));
    assert_eq!(manifest["check_summary"]["status"], json!("pass"));
    assert_eq!(manifest["check_summary"]["pass"], json!(1));
    assert_eq!(manifest["include_user_names"], json!(false));
    let snapshot: Value = serde_json::from_str(&files[2].content).expect("snapshot json");
    assert_eq!(snapshot["preset_names_excluded"], json!(true));
    assert_eq!(snapshot["view_names_excluded"], json!(true));
    assert_eq!(snapshot["device_identity_excluded"], json!(true));
    assert_eq!(snapshot["device"]["model"], json!("tiny2lite"));
    assert!(!files[2].content.contains("SECRET-123"));
    assert!(!files[2].content.contains("SECRET PRESET"));
    let report: Value = serde_json::from_str(&files[1].content).expect("report json");
    assert!(report["devices"][0].get("serial").is_none());
    assert!(report["devices"][0].get("video_node").is_none());
    assert_eq!(report["devices"][0]["video_node_present"], json!(true));
    assert!(!files[1].content.contains("SECRET PRODUCT NAME"));
    assert!(!files[1].content.contains("SECRET-PORT"));
    for file in &files {
        assert!(!file.content.contains("SECRET-123"), "{}", file.name);
        assert!(
            !file.content.contains("SECRET PRODUCT NAME"),
            "{}",
            file.name
        );
        assert!(!file.content.contains("SECRET-PORT"), "{}", file.name);
        assert!(!file.content.contains("SECRET-VIDEO-NODE"), "{}", file.name);
        assert!(!file.content.contains("SECRET PRESET"), "{}", file.name);
        assert!(!file.content.contains("SECRET VIEW"), "{}", file.name);
        assert!(!file.content.contains("Alice"), "{}", file.name);
    }
    let log = &files[5].content;
    assert_eq!(log.lines().count(), 200);
    assert!(log.contains("log line 247"));
    assert!(log.contains("<redacted>"));
    assert!(!log.contains("OLD PRESET"));
    assert!(!log.contains("C:\\Users\\Alice"));
    assert!(!log.contains("/home/Alice"));
    assert!(log.matches("C:\\Users\\<redacted>").count() >= 2);
    assert!(files[4].content.contains("saved <redacted>"));
}

#[test]
fn support_bundle_is_a_valid_bounded_zip_archive() {
    let state = support_state();
    let bytes = build_support_bundle(&state, 777).expect("bundle bytes");
    assert!(bytes.len() > 500);
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("zip archive");
    let mut contents = String::new();
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).expect("zip entry");
        let entry_name = file.name().expect("entry name").to_string();
        names.push(entry_name.clone());
        let mut text = String::new();
        file.read_to_string(&mut text).expect("utf8 entry");
        if entry_name == "app-log-tail.txt" {
            assert!(text.lines().count() <= 200);
        }
        assert!(!text.contains("SECRET-123"));
        assert!(!text.contains("SECRET PRESET"));
        assert!(!text.contains("SECRET VIEW"));
        assert!(!text.contains("SECRET PRODUCT NAME"));
        assert!(!text.contains("SECRET-VIDEO-NODE"));
        assert!(!text.contains("Alice"));
        contents.push_str(&text);
    }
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
    assert!(contents.contains("tiny2lite"));
    assert!(contents.contains("1.5.0"));
}

#[test]
fn diagnostics_copy_actions_redact_report_and_log_tail() {
    let mut state = support_state();
    let report = state
        .activate_hit(Hit::DiagnosticsCopyReport)
        .into_iter()
        .find_map(|effect| match effect {
            Effect::CopyText(text) => Some(text),
            _ => None,
        })
        .expect("report copy");
    assert!(report.contains("tiny2lite"));
    assert!(!report.contains("SECRET-123"));
    assert!(!report.contains("SECRET-VIDEO-NODE"));
    assert!(!report.contains("SECRET-PORT"));
    assert!(!report.contains("SECRET PRODUCT NAME"));
    let log = state
        .activate_hit(Hit::DiagnosticsCopyLog)
        .into_iter()
        .find_map(|effect| match effect {
            Effect::CopyText(text) => Some(text),
            _ => None,
        })
        .expect("log copy");
    assert_eq!(log.lines().count(), 200);
    assert!(log.contains("log line 247"));
    assert!(log.contains("<redacted>"));
    for secret in [
        "SECRET-123",
        "SECRET PRESET",
        "SECRET VIEW",
        "SECRET PRODUCT NAME",
        "SECRET-VIDEO-NODE",
        "Alice",
        "OLD PRESET",
    ] {
        assert!(!log.contains(secret), "{secret}");
    }
}

#[test]
fn support_bundle_handles_no_check_report() {
    let mut state = support_state();
    state.camera_check_report = None;
    let files = support_bundle_files(&state, 42);
    let manifest: Value = serde_json::from_str(&files[0].content).expect("manifest json");
    assert_eq!(manifest["check_summary"]["status"], json!("not_run"));
    let check: Value = serde_json::from_str(&files[3].content).expect("check json");
    assert_eq!(check["status"], json!("not_run"));
}

#[test]
fn support_bundle_hits_export_and_copy_path() {
    let mut state = State::new(false);
    let effects = state.activate_hit(Hit::ExportSupportBundle);
    assert!(effects.contains(&Effect::ExportSupportBundle));
    assert_eq!(
        state.hit_disabled_reason(Hit::CopySupportBundlePath),
        Some("no support bundle exported yet".into())
    );
    let _ = state.activate_hit(Hit::CopySupportBundlePath);
    assert!(
        state
            .error
            .as_deref()
            .unwrap_or("")
            .contains("no support bundle")
    );
    state.apply_support_bundle_saved("C:\\support\\bundle.zip".into(), 1234, 555);
    assert_eq!(state.support_bundle_path(), Some("C:\\support\\bundle.zip"));
    let effects = state.activate_hit(Hit::CopySupportBundlePath);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::CopyText(path) if path == "C:\\support\\bundle.zip"
    )));
}
