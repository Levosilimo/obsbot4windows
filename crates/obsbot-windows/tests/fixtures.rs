use obsbot_device::family::frame::{Answer, parse_answer};
use obsbot_device::models::tiny2lite::decode;
use obsbot_windows::xu::TINY2LITE_XU_GUID;
use serde_json::{Value, json};

const WINDOWS_STATUS: &str = include_str!("fixtures/windows_status.hex");
const WINDOWS_FIRMWARE_REPLY: &str = include_str!("fixtures/windows_firmware_reply.hex");

fn bytes(text: &str) -> Vec<u8> {
    hex::decode(text.trim()).expect("hex fixture")
}

#[test]
fn the_windows_status_fixture_is_a_full_status_block_and_decodes() {
    let raw = bytes(WINDOWS_STATUS);
    assert_eq!(raw.len(), 60);
    let block: [u8; 60] = raw.try_into().expect("60-byte status block");
    let status = decode::status(&block);
    assert_eq!(status["asleep"], Value::Bool(true));
    assert_eq!(
        status["exposure.anti_flicker"],
        Value::String("60hz".into())
    );
    assert_eq!(status["exposure.hdr"], Value::Bool(false));
    assert_eq!(status["exposure.region"], Value::String("face".into()));
    assert_eq!(status["audio.noise_reduction"], Value::String("off".into()));
    assert_eq!(status["sleep.auto.enabled"], Value::Bool(true));
    assert_eq!(status["sleep.auto.seconds"], json!(120));
    assert_eq!(status["tracking.mode"], Value::String("static".into()));
    assert_eq!(status["tracking.profile"], Value::String("sport".into()));
    assert_eq!(status["image.frame_rate"], json!(60));
    assert_eq!(status["zoom.field_of_view"], Value::String("wide".into()));
    assert_eq!(status["led.brightness"], json!(1));
}

#[test]
fn the_windows_firmware_reply_matches_the_query_codec_and_decodes() {
    let raw = bytes(WINDOWS_FIRMWARE_REPLY);
    assert_eq!(raw.len(), 60);
    let sequence = u16::from_le_bytes([raw[2], raw[3]]);
    let value = match parse_answer(&raw, sequence, 0x0408) {
        Some(Answer::Value(value)) => value.to_vec(),
        other => panic!("expected a value answer, got {other:?}"),
    };
    assert_eq!(sequence, 0x97f8);
    assert_eq!(value, vec![0x03, 0x05, 0x02, 0x06, 0, 0, 0, 0]);
    assert_eq!(decode::firmware(&value).as_deref(), Some("6.2.5.3"));
    assert_eq!(u16::from_le_bytes([raw[10], raw[11]]), 0x0408);
}

#[test]
fn the_windows_probe_metadata_names_the_captured_unit_and_lengths() {
    let report = include_str!("fixtures/windows_probe.txt");
    assert!(report.contains("build 22621"));
    assert!(report.contains("Source: media_foundation"));
    assert!(report.contains("Node id: 2"));
    assert!(report.contains("0x06=60, 0x02=60, 0x0c=60, 0x0d=60"));
    assert!(report.contains("vid_3564&pid_fef9&mi_00"));
    assert_eq!(
        TINY2LITE_XU_GUID.to_string(),
        "9a1e7291-6843-4683-6d92-39bc7906ee49"
    );
}
