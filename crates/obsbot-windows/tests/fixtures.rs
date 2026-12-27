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

const WINDOWS_CONTROLS: &str = include_str!("fixtures/windows_controls.txt");

#[test]
fn the_windows_controls_probe_records_ranges_roundtrips_refusals_and_restore() {
    for expected in [
        "asleep_before=true",
        "asleep_after_wake=false",
        "asleep_after_restore=true",
        "failures=[]",
        "range image.brightness Ok(Some(ControlRange { min: 0, max: 100, step: 1, default: 50 }))",
        "range exposure.compensation Ok(Some(ControlRange { min: 0, max: 18, step: 1, default: 9 }))",
        "range exposure.gain Ok(Some(ControlRange { min: 1, max: 64, step: 1, default: 1 }))",
        "range image.white_balance.auto Ok(Some(ControlRange { min: 0, max: 1, step: 1, default: 1 }))",
        "range image.white_balance.temperature Ok(Some(ControlRange { min: 2000, max: 10000, step: 100, default: 5000 }))",
        "range exposure.mode Ok(Some(ControlRange { min: 0, max: 1, step: 1, default: 0 }))",
        "range exposure.time Ok(Some(ControlRange { min: 1, max: 2500, step: 1, default: 313 }))",
        "range focus.mode Ok(Some(ControlRange { min: 0, max: 1, step: 1, default: 1 }))",
        "range focus.position Ok(Some(ControlRange { min: 0, max: 100, step: 1, default: 0 }))",
        "range exposure.anti_flicker Ok(Some(ControlRange { min: 0, max: 3, step: 1, default: 3 }))",
        "range zoom.factor Ok(Some(ControlRange { min: 0, max: 100, step: 1, default: 0 }))",
        "roundtrip image.brightness initial=50 set(75)=Ok(()) read=Ok(75) restore=Ok(()) final=Ok(50)",
        "roundtrip exposure.anti_flicker set(3)=Ok(()) read=Ok(3)",
        "rejected image.brightness 101 expected_rejected=true",
        "after_rejected image.brightness=Ok(50)",
        "rejected exposure.time auto expected_rejected=true",
        "rejected exposure.gain auto expected_rejected=true",
        "roundtrip exposure.time set(1250)=Ok(()) read=Ok(1250)",
        "roundtrip exposure.time set(625)=Ok(()) read=Ok(625)",
        "roundtrip exposure.time set(2500)=Ok(()) read=Ok(2500)",
        "roundtrip exposure.time set(1)=Ok(()) read=Ok(1)",
        "clamp exposure.time set(3000)=Ok(()) read=Ok(2500)",
        "rejected exposure.time 0 expected_rejected=true",
        "roundtrip exposure.gain initial=64 set(10)=Ok(()) read=Ok(10) restore=Ok(()) final=Ok(64)",
        "rejected exposure.mode 2 expected_rejected=true",
        "rejected image.white_balance.temperature auto expected_rejected=true",
        "white_balance.auto manual set=Ok(()) read=Ok(0)",
        "roundtrip image.white_balance.temperature initial=4100 set(3800)=Ok(()) read=Ok(3800) restore=Ok(()) final=Ok(4100)",
        "rejected white_balance.auto 2 expected_rejected=true",
        "white_balance.auto auto set=Ok(()) read=Ok(1) temp=Ok(4100)",
        "rejected focus.position auto expected_rejected=true",
        "focus.mode manual set=Ok(()) read=Ok(0)",
        "roundtrip focus.position initial=7 set(20)=Ok(()) read=Ok(20) restore=Ok(()) final=Ok(7)",
        "rejected focus.position 101 expected_rejected=true",
        "rejected focus.mode 2 expected_rejected=true",
        "focus.mode auto set=Ok(()) read=Ok(1) pos=Ok(7)",
        "roundtrip zoom.factor initial=0 set(50)=Ok(()) read=50 settled_ms=Some(",
        "query=Some({\"zoom.factor\": Number(2.51)})",
        "roundtrip zoom.factor restore(0)=Ok(()) read=0 settled_ms=Some(",
        "unknown_range=Ok(None)",
        "sleep sent=Ok(())",
    ] {
        assert!(WINDOWS_CONTROLS.contains(expected), "missing {expected:?}");
    }
}

const WINDOWS_BUS: &str = include_str!("fixtures/windows_bus.txt");

#[test]
fn the_windows_bus_probe_records_tiny2lite_facts_open_and_lock_contention() {
    for expected in [
        "scan_count=1",
        "scan path=7&2d79cc36&0&3 devnum=54 model=tiny2lite vendor=3564 product=fef9 bcd=0510",
        "product_name=Some(\"OBSBOT Tiny 2 Lite\")",
        "interfaces=[\"0e\", \"0e\", \"01\", \"01\"]",
        "units=[\"2:9a1e7291-6843-4683-6d92-39bc7906ee49:19\"]",
        "serial_present=false",
        "MI_00#8&34a56107&0&0000#{e5323777-f976-4f5b-9b55-b94699c46e44}",
        "open=Ok",
        "status_asleep=Some(Bool(true)) status_values=20",
        "usb_name=Some(String(\"OBSBOT Tiny 2 Lite StreamCamera\"))",
        "on_air_active=Some(Bool(false)) on_air_apps=Some(Array [])",
        "lock_wait_seconds=5",
        "lock_first=Ok(())",
        "lock_contention=Err(Locked)",
        "lock_after_release=Ok(())",
    ] {
        assert!(WINDOWS_BUS.contains(expected), "missing {expected:?}");
    }
}

const WINDOWS_ON_AIR: &str = include_str!("fixtures/windows_onair.txt");

#[test]
fn the_windows_on_air_probe_detects_a_streaming_process_and_clears_afterwards() {
    for expected in [
        "idle_active=Some(Bool(false)) idle_apps=Some(Array [])",
        "during active=true apps=[{\"name\":\"on_air_probe.exe\"}]",
        "stream_samples=",
        "stream_done=true",
        "after_active=Some(Bool(false)) after_apps=Some(Array []) active_seen=true",
    ] {
        assert!(WINDOWS_ON_AIR.contains(expected), "missing {expected:?}");
    }
}

const WINDOWS_MATRIX: &str = include_str!("fixtures/windows_matrix.txt");

#[test]
fn the_windows_matrix_fixture_records_measured_windows_behavior() {
    for expected in [
        "firmware 6.2.5.3",
        "value=33000 expected=31300 code=0 readback=31300",
        "value=300 expected=200 code=0 readback=200",
        "value=2.0 code=0 readback=1.99 expected_quantized=1.99",
        "B gimbal.turn/stop\tpass\tbefore=0.1 after=34.7 moved_elapsed_ms=1846",
        "B preset.recall static\tpass\tslot=2 exit=0 pose=(24.8, -14.9) elapsed_ms=882 tracking.mode_after=\"static\"",
        "C2 usb.name cycle MatrixCam\tfail\ttarget=MatrixCam",
        "gone_ms=2221 back_ms=22234",
        "C audio.enabled restart\tpass\ttarget=False",
        "D single-instance refusal\tpass\texit=1 elapsed_ms=34",
        "D concurrent clients 8x4\tpass\tclients=8 commands_each=4 total=32 elapsed_ms=740",
        "E on_air during MF stream\tpass\tactive=True apps=[{\"name\": \"on_air_probe.exe\"}]",
        "E OBS on_air active\tpass\tactive=True apps=[{\"name\": \"obs64.exe\"}]",
        "E Chrome on_air active\tpass\tactive=True apps=[{\"name\": \"chrome.exe\"}]",
        "E daemon control during Chrome\tpass",
        "image.frame_rate read-only status=30 (initial 60)",
        "OBS scene mismatch",
    ] {
        assert!(WINDOWS_MATRIX.contains(expected), "missing {expected:?}");
    }
}
