use crate::camera_check::{CameraCheckReport, CheckStatus};
use crate::model::{ConnectionState, State};
use crate::shell::sanitized_report;
use obsbot_proto::State as ProtoState;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub const SUPPORT_BUNDLE_SCHEMA_VERSION: u32 = 1;
pub const SUPPORT_BUNDLE_MAX_LOG_LINES: usize = 200;
pub const SUPPORT_BUNDLE_MAX_LOG_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportBundleFile {
    pub name: String,
    pub content: String,
}

pub fn support_bundle_files(state: &State, created_at_ms: u64) -> Vec<SupportBundleFile> {
    let tokens = sensitive_tokens(state);
    let report = sanitized_report(&state.devices);
    let check_summary = check_summary(state.camera_check_report());
    let manifest = json!({
        "schema_version": SUPPORT_BUNDLE_SCHEMA_VERSION,
        "app_version": app_version(state),
        "created_at_ms": created_at_ms,
        "model": state.device.as_ref().map(|device| device.model.clone()),
        "firmware": state.firmware().map(str::to_string),
        "check_summary": check_summary,
        "include_user_names": false,
        "redactions": [
            "device_ids",
            "device_names",
            "serials",
            "usb_product_names",
            "usb_port_paths",
            "preset_names",
            "view_names",
            "on_air_application_names",
            "local_user_paths"
        ],
        "files": [
            "manifest.json",
            "device-report.json",
            "state-snapshot.json",
            "camera-check.json",
            "events.log",
            "app-log-tail.txt"
        ]
    });
    let snapshot = state_snapshot(state, &tokens);
    let check = camera_check_content(state.camera_check_report(), &tokens);
    let events = state
        .events
        .iter()
        .map(|event| {
            redact_text(
                &format!("{} {} {}", event.timestamp_ms, event.kind, event.message),
                &tokens,
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let log_tail = redact_text(&bounded_log_tail(&state.diagnostics.log_tail), &tokens);
    vec![
        SupportBundleFile {
            name: "manifest.json".into(),
            content: pretty_json(&manifest),
        },
        SupportBundleFile {
            name: "device-report.json".into(),
            content: redact_text(&report, &tokens),
        },
        SupportBundleFile {
            name: "state-snapshot.json".into(),
            content: pretty_json(&snapshot),
        },
        SupportBundleFile {
            name: "camera-check.json".into(),
            content: check,
        },
        SupportBundleFile {
            name: "events.log".into(),
            content: redact_text(&events, &tokens),
        },
        SupportBundleFile {
            name: "app-log-tail.txt".into(),
            content: log_tail,
        },
    ]
}

pub fn redacted_device_report(state: &State) -> String {
    let tokens = sensitive_tokens(state);
    redact_text(&sanitized_report(&state.devices), &tokens)
}

pub fn redacted_log_tail(state: &State) -> String {
    let tokens = sensitive_tokens(state);
    redact_text(&bounded_log_tail(&state.diagnostics.log_tail), &tokens)
}

pub fn build_support_bundle(state: &State, created_at_ms: u64) -> Result<Vec<u8>, String> {
    let files = support_bundle_files(state, created_at_ms);
    let cursor = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(cursor);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for file in files {
        zip.start_file(file.name, options)
            .map_err(|error| format!("cannot start bundle entry: {error}"))?;
        zip.write_all(file.content.as_bytes())
            .map_err(|error| format!("cannot write bundle entry: {error}"))?;
    }
    let cursor = zip
        .finish()
        .map_err(|error| format!("cannot finish bundle archive: {error}"))?;
    Ok(cursor.into_inner())
}

fn app_version(state: &State) -> String {
    if state.diagnostics.version.trim().is_empty() {
        "unknown".into()
    } else {
        state.diagnostics.version.clone()
    }
}

fn pretty_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into())
}

fn check_summary(report: Option<&CameraCheckReport>) -> Value {
    let Some(report) = report else {
        return json!({"status": "not_run"});
    };
    let pass = report
        .rows
        .iter()
        .filter(|row| row.status == CheckStatus::Pass)
        .count();
    let warn = report
        .rows
        .iter()
        .filter(|row| matches!(row.status, CheckStatus::Warn | CheckStatus::Skip))
        .count();
    let fail = report
        .rows
        .iter()
        .filter(|row| row.status == CheckStatus::Fail)
        .count();
    json!({
        "status": report.overall.label(),
        "check_id": report.check_id,
        "duration_ms": report.duration_ms,
        "pass": pass,
        "warn": warn,
        "fail": fail,
        "cancelled": report.cancelled
    })
}

fn camera_check_content(report: Option<&CameraCheckReport>, tokens: &[String]) -> String {
    match report {
        Some(report) => redact_text(&report.to_json_pretty(), tokens),
        None => pretty_json(&json!({"status": "not_run"})),
    }
}

fn state_snapshot(state: &State, tokens: &[String]) -> Value {
    let connection = match &state.connection {
        ConnectionState::Connecting => "connecting",
        ConnectionState::Connected => "connected",
        ConnectionState::Disconnected(_) => "disconnected",
    };
    let device_summary = state.device.as_ref().map(|device| {
        json!({
            "model": device.model,
            "support": format!("{:?}", device.support),
            "firmware": device.firmware,
        })
    });
    let last_command = state.last_command.as_ref().map(|command| {
        json!({
            "target": redact_text(&command.target, tokens),
            "ok": command.ok,
            "message": command.message.as_deref().map(|message| redact_text(message, tokens)),
        })
    });
    json!({
        "schema_version": SUPPORT_BUNDLE_SCHEMA_VERSION,
        "connection": connection,
        "daemon_version": state.daemon_version,
        "device": device_summary,
        "rev": state.rev,
        "available": state.available,
        "asleep": state.asleep,
        "on_air": state.on_air,
        "on_air_application_count": state.on_air_apps.len(),
        "preview": {
            "state": state.preview.state.as_str(),
            "frames": state.preview.frames,
            "dropped_frames": state.preview.dropped_frames,
            "errors": state.preview.errors,
            "measured_fps": state.preview.measured_fps,
            "format": state.preview.format.as_ref().map(|format| format.line()),
            "stalled": state.preview.stalled,
            "conflict_application_count": state.preview.conflict_apps.len(),
        },
        "pending_paths": state.pending.iter().cloned().collect::<Vec<_>>(),
        "unread_paths": state.unread.iter().cloned().collect::<Vec<_>>(),
        "tracking_mode": state.tracking,
        "gimbal": {"pan": state.pan, "tilt": state.tilt},
        "last_command": last_command,
        "last_error": state.error.as_deref().map(|error| redact_text(error, tokens)),
        "last_event": redact_text(&state.last_event, tokens),
        "activity_count": state.events.len(),
        "preset_names_excluded": true,
        "view_names_excluded": true,
        "device_identity_excluded": true,
    })
}

fn sensitive_tokens(state: &State) -> Vec<String> {
    let mut set = BTreeSet::new();
    for device in &state.devices {
        push_token(&mut set, &device.id);
        push_token(&mut set, &device.name);
        if let Some(serial) = &device.serial {
            push_token(&mut set, serial);
        }
        if let Some(product_name) = &device.usb.product_name {
            push_token(&mut set, product_name);
        }
        push_token(&mut set, &device.usb.path);
    }
    if let Some(device) = &state.device {
        push_token(&mut set, &device.id);
        push_token(&mut set, &device.name);
        if let Some(serial) = &device.serial {
            push_token(&mut set, serial);
        }
        if let Some(product_name) = &device.usb.product_name {
            push_token(&mut set, product_name);
        }
        push_token(&mut set, &device.usb.path);
    }
    if let Some(raw) = &state.raw_state {
        collect_list_names(raw, "presets", &mut set);
        collect_list_names(raw, "views", &mut set);
    }
    let mut tokens: Vec<String> = set.into_iter().filter(|token| token.len() >= 2).collect();
    tokens.sort_by_key(|token| std::cmp::Reverse(token.len()));
    tokens
}

fn push_token(set: &mut BTreeSet<String>, value: &str) {
    let trimmed = value.trim();
    if !trimmed.is_empty() {
        set.insert(trimmed.to_string());
    }
}

fn collect_list_names(raw: &ProtoState, path: &str, set: &mut BTreeSet<String>) {
    let Some(list) = raw.at(path).and_then(Value::as_array) else {
        return;
    };
    for item in list {
        let Some(object) = item.as_object() else {
            continue;
        };
        if let Some(name) = object.get("name").and_then(Value::as_str) {
            push_token(set, name);
        }
    }
}

fn redact_text(text: &str, tokens: &[String]) -> String {
    let mut redacted = redact_local_user_paths(text);
    redacted = redact_json_name_values(&redacted);
    for token in tokens {
        if redacted.contains(token.as_str()) {
            redacted = redacted.replace(token.as_str(), "<redacted>");
        }
    }
    redacted
}

fn redact_local_user_paths(text: &str) -> String {
    let mut value = text.to_string();
    for prefix in ["C:\\Users\\", "c:\\users\\", "/home/"] {
        let mut cursor = 0usize;
        while let Some(relative) = value[cursor..].find(prefix) {
            let start = cursor + relative;
            let after = start + prefix.len();
            let suffix = &value[after..];
            let Some(end_offset) = suffix.find(['\\', '/']) else {
                break;
            };
            if end_offset == 0 {
                let replacement = format!("{prefix}<redacted>");
                value = format!("{}{}{}", &value[..start], replacement, &suffix[1..]);
                cursor = start + replacement.len();
                continue;
            }
            let user = &suffix[..end_offset];
            if user == "<redacted>" {
                cursor = after + end_offset;
                continue;
            }
            value = format!(
                "{}{}<redacted>{}",
                &value[..start],
                prefix,
                &suffix[end_offset..]
            );
            cursor = start + prefix.len() + "<redacted>".len();
        }
    }
    value
}

fn redact_json_name_values(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(position) = rest.find("\"name\"") {
        result.push_str(&rest[..position]);
        result.push_str("\"name\"");
        let after_key = &rest[position + 6..];
        let leading = after_key.len() - after_key.trim_start_matches([' ', '\t']).len();
        result.push_str(&after_key[..leading]);
        let after_ws = &after_key[leading..];
        let Some(after_colon) = after_ws.strip_prefix(':') else {
            rest = after_ws;
            continue;
        };
        result.push(':');
        let spaces = after_colon.len() - after_colon.trim_start_matches([' ', '\t']).len();
        result.push_str(&after_colon[..spaces]);
        let after_spaces = &after_colon[spaces..];
        let Some(after_quote) = after_spaces.strip_prefix('"') else {
            rest = after_spaces;
            continue;
        };
        let mut escaped = false;
        let mut end = None;
        for (index, ch) in after_quote.char_indices() {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                end = Some(index);
                break;
            }
        }
        if let Some(index) = end {
            result.push_str("\"<redacted>\"");
            rest = &after_quote[index + 1..];
        } else {
            result.push('"');
            result.push_str(after_quote);
            rest = "";
        }
    }
    result.push_str(rest);
    result
}

fn bounded_log_tail(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(SUPPORT_BUNDLE_MAX_LOG_LINES);
    let mut joined = lines[start..].join("\n");
    if joined.len() > SUPPORT_BUNDLE_MAX_LOG_BYTES {
        let mut cut = joined.len() - SUPPORT_BUNDLE_MAX_LOG_BYTES;
        while cut < joined.len() && !joined.is_char_boundary(cut) {
            cut += 1;
        }
        joined = joined[cut..].to_string();
    }
    joined
}
