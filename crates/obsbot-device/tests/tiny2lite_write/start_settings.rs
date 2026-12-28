use super::*;

// #89: the start picture settings, `power_on.settings.*`, in the initial-state block.

/// The block of capture 08 with nothing set: the camera's block before the camera session of
/// 2026-12-05, and the block it restored at the end (measured 2026-12-05).
const UNSET_BLOCK: &str =
    "feffffffffffffff80ffffffffffffff00000000ffffffff00000000000000000000000000000000";
/// The block written and read back in that session; a USB re-plug applied each value
/// (measured 2026-12-05).
const MEASURED_T1: &str =
    "fe010100000001000c3200100005d80e000000003c28462d00000000000000000000000000000000";

/// Every frame `leaf = value` sends on a camera whose `0x3e84` answers `block`, queries
/// included, and the data of its `0x3e44` frame.
fn write_start(
    block: &[u8],
    leaf: &str,
    value: Value,
) -> (Vec<obsbot_device::contract::Frame>, Vec<u8>) {
    write_start_on(recorded(), block, leaf, value)
}

/// [`write_start`] on `camera`, after the model read its live groups (status and `uvc`) as the
/// daemon's poll does: a start setting's mode fills its group from them. The reads send
/// nothing.
fn write_start_on(
    camera: obsbot_device::transport::replay::Replay,
    block: &[u8],
    leaf: &str,
    value: Value,
) -> (Vec<obsbot_device::contract::Frame>, Vec<u8>) {
    use obsbot_device::models::tiny2lite::model::SELECTORS;
    use obsbot_device::transport::checked::classify;
    use obsbot_device::transport::replay::Sent;
    let (mut cam, log) = model(camera.answer(0x04, 0x3e84, block));
    cam.read("status", &Ctx::none()).unwrap();
    cam.read("uvc", &Ctx::none()).unwrap();
    cam.apply(leaf, &value, &Ctx::none())
        .unwrap_or_else(|e| panic!("{leaf} = {value}: {e}"));
    let frames = log
        .sent()
        .into_iter()
        .map(|s| match s {
            Sent::Xu { selector, data } => classify(&SELECTORS, selector, &data).unwrap(),
            Sent::Ctrl { .. } => panic!("{leaf}: no UVC control"),
        })
        .collect();
    let data = payloads(&log).pop().expect("one 0x3e44 frame");
    (frames, data)
}

/// The leaves of the session's block that a `set` writes with a value, the values it wrote and
/// the bytes each owns in the block (the camera's handler, #89). The session's white balance
/// (bytes 13-15) is only read and cleared since the 1.5.0-rc.2 check.
const T1_LEAVES: [(&str, &str, &[usize]); 10] = [
    ("power_on.settings.tracking.profile", r#""sport""#, &[1]),
    ("power_on.settings.focus.mode", r#""continuous""#, &[2]),
    ("power_on.settings.focus.region", r#""global""#, &[3]),
    ("power_on.settings.exposure.mode", r#""auto""#, &[6]),
    ("power_on.settings.exposure.region", r#""global""#, &[7]),
    ("power_on.settings.exposure.compensation", "12", &[8]),
    ("power_on.settings.image.contrast", "60", &[20]),
    ("power_on.settings.image.saturation", "40", &[21]),
    ("power_on.settings.image.sharpness", "70", &[22]),
    ("power_on.settings.image.hue", "45", &[23]),
];

/// Each write is one read and one write of the block: query `0x3e84`, then framed `0x3e44`
/// with nothing after it (the camera sends no reply to it, measured 2026-12-05; the readback
/// is the next poll of `0x3e84`).
#[test]
fn a_start_setting_reads_the_block_and_writes_it_once() {
    let unset = hex(UNSET_BLOCK);
    for (leaf, value, _) in T1_LEAVES {
        let (frames, _) = write_start(&unset, leaf, serde_json::from_str(value).unwrap());
        let query = obsbot_device::contract::Frame::Query {
            selector: 2,
            receiver: 0x04,
            command: 0x3e84,
        };
        assert_eq!(frames, [query, framed(0x3e44)], "{leaf}");
    }
}

/// The bytes a start setting's mode fills when they are not set: the rest of its group.
fn group_of(leaf: &str) -> &'static [usize] {
    match leaf {
        "power_on.settings.focus.mode" => &[3],
        "power_on.settings.exposure.mode" => &[7, 8],
        _ => &[],
    }
}

/// The values of the session written one at a time from the unset block give the session's
/// block in every byte they own, and each write leaves every other byte as the camera
/// reported it (the start mode, the groups of the other leaves, the stale bytes the vendor app
/// leaves behind), but for a mode the unset rest of its group, which it fills. The result
/// reads back as the session's values; its white balance group, which no `set` writes with a
/// value, is there from the start, as a block the vendor app stored.
#[test]
fn start_settings_patch_only_their_own_bytes_and_give_the_measured_block() {
    use obsbot_device::models::tiny2lite::decode;
    let t1 = hex(MEASURED_T1);
    let mut block = hex(UNSET_BLOCK);
    block[13..16].copy_from_slice(&t1[13..16]);
    for (leaf, value, owned) in T1_LEAVES {
        let (_, written) = write_start(&block, leaf, serde_json::from_str(value).unwrap());
        for (i, (before, after)) in block.iter().zip(&written).enumerate() {
            if owned.contains(&i) {
                assert_eq!(*after, t1[i], "{leaf}: byte {i} as measured");
            } else if !group_of(leaf).contains(&i) {
                assert_eq!(after, before, "{leaf}: byte {i} kept");
            }
        }
        block = written;
    }
    assert_eq!(decode::start_settings(&block), decode::start_settings(&t1));
}

// The rc.1 check (2026-12-05): `exposure.mode=auto` written on an unset group stored byte 6
// `01` with byte 7 `ff` and byte 8 `80`; at the next boot the camera applied region 255 live
// and skipped the rest of the block (compensation, contrast, saturation). With the whole
// group stored, the whole block applied. A mode stores its group whole.

/// The rc.1 patch, as the daemon applies it (the model's order, mode first): the stored
/// exposure group is whole, the region from the camera's live one (face in the status block),
/// the compensation as written; the exposure mode alone fills the compensation from the
/// live one too (here 9), in the block's encoding (live 12 is block 12, measured).
#[test]
fn a_start_mode_written_alone_stores_its_whole_group() {
    let leaves = [
        "power_on.settings.image.contrast",
        "power_on.settings.image.saturation",
        "power_on.settings.exposure.mode",
        "power_on.settings.exposure.compensation",
    ];
    let values = [json!(60), json!(40), json!("auto"), json!(12)];
    let (cam, _) = model(recorded());
    let mut block = hex(UNSET_BLOCK);
    for leaf in cam.order(&leaves) {
        let at = leaves.iter().position(|l| *l == leaf).unwrap();
        block = write_start(&block, &leaf, values[at].clone()).1;
    }
    assert_eq!(
        &block[6..9],
        [0x01, 0x01, 12],
        "mode auto, region face, +12"
    );
    assert_eq!(&block[20..22], [60, 40]);
    // the mode alone: the live compensation, 12 on this camera
    let unset = hex(UNSET_BLOCK);
    let live = recorded().ctrl(0x0098_091c, 12);
    let (_, alone) = write_start_on(
        live,
        &unset,
        "power_on.settings.exposure.mode",
        json!("auto"),
    );
    let mut want = unset.clone();
    want[6..9].copy_from_slice(&[0x01, 0x01, 12]);
    assert_eq!(alone, want, "only the exposure group changes");
}

/// The focus group the same way: `focus.mode=continuous` stores the live focus region (status
/// byte 0x0d) at byte 3.
#[test]
fn the_focus_mode_stores_its_whole_group() {
    let unset = hex(UNSET_BLOCK);
    let mut status = block(STATUS);
    status[0x0d] = 0; // live focus region global
    let (_, focus) = write_start_on(
        recorded().buffer(6, status),
        &unset,
        "power_on.settings.focus.mode",
        json!("continuous"),
    );
    assert_eq!(&focus[2..4], [0x01, 0x00]);
}

/// The fill stores no white balance: a manual group at 5000 K (the live default the rc.2 fill
/// wrote) made the camera apply none of the start settings at power-on, 3800 K applied
/// (1.5.0-rc.2 check, 2026-12-05). No mode, the white balance mode with a value included,
/// adds a byte of 13-15, on an unset block or on one the vendor app stored, with the live
/// manual temperature known.
#[test]
fn the_fill_never_touches_the_white_balance_group() {
    use obsbot_device::models::tiny2lite::write::whole_group;
    let (cam, _) = model(recorded());
    let desc = cam.description().clone();
    let live: obsbot_proto::Values = [
        ("exposure.region", json!("face")),
        ("exposure.compensation", json!(9)),
        ("focus.region", json!("global")),
        ("image.white_balance.auto", json!(false)),
        ("image.white_balance.temperature", json!(5000)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    for block in [hex(UNSET_BLOCK), hex(MEASURED_T1)] {
        for (leaf, value) in [
            ("power_on.settings.exposure.mode", json!("auto")),
            ("power_on.settings.focus.mode", json!("continuous")),
            ("power_on.settings.image.white_balance.auto", json!(false)),
            ("power_on.settings.image.white_balance.auto", Value::Null),
        ] {
            let fill = whole_group(&desc, &live, leaf, &value, &block, &[])
                .unwrap_or_else(|e| panic!("{leaf} = {value}: {e}"));
            assert!(
                fill.iter().all(|(at, _)| !(13..16).contains(at)),
                "{leaf} = {value} fills {fill:?}"
            );
        }
    }
}

/// A dependent already set stays: a mode written again over a whole group changes nothing,
/// a stale region the vendor app left (a value, under an unset mode) is kept and only the
/// compensation is filled; a dependent set later patches only its own byte.
#[test]
fn a_set_dependent_stays_and_a_later_one_patches_only_its_byte() {
    let t1 = hex(MEASURED_T1);
    let (_, again) = write_start(&t1, "power_on.settings.exposure.mode", json!("auto"));
    assert_eq!(
        again, t1,
        "global and 12 stay (the live ones are face and 9)"
    );
    let mut stale = hex(UNSET_BLOCK);
    stale[7] = 0x00;
    let (_, filled) = write_start(&stale, "power_on.settings.exposure.mode", json!("auto"));
    assert_eq!(&filled[6..9], [0x01, 0x00, 9]);
    let (_, later) = write_start(
        &filled,
        "power_on.settings.exposure.compensation",
        json!(14),
    );
    let mut want = filled.clone();
    want[8] = 14;
    assert_eq!(later, want);
}

/// No value to fill with: the live region not read yet, or read as one the block cannot
/// hold (`raw:255`, as after the rc.1 boot) and no default. The mode is refused, the block is
/// not written, and the message names the leaf to set first.
#[test]
fn a_start_mode_with_no_value_for_its_group_is_refused() {
    use obsbot_device::contract::Frame;
    let unset = hex(UNSET_BLOCK);
    let query = Frame::Query {
        selector: 2,
        receiver: 0x04,
        command: 0x3e84,
    };
    for (leaf, value, first) in [
        (
            "power_on.settings.exposure.mode",
            json!("auto"),
            "exposure.region",
        ),
        (
            "power_on.settings.focus.mode",
            json!("continuous"),
            "focus.region",
        ),
    ] {
        // not read
        let (mut cam, log) = model(recorded().answer(0x04, 0x3e84, &unset));
        let e = cam.apply(leaf, &value, &Ctx::none()).unwrap_err();
        assert!(e.to_string().contains(&format!("set {first} first")), "{e}");
        let sent: Vec<Frame> = log
            .sent()
            .into_iter()
            .map(|s| match s {
                obsbot_device::transport::replay::Sent::Xu { selector, data } => {
                    obsbot_device::transport::checked::classify(
                        &obsbot_device::models::tiny2lite::model::SELECTORS,
                        selector,
                        &data,
                    )
                    .unwrap()
                }
                _ => panic!("{leaf}: no UVC control"),
            })
            .collect();
        assert_eq!(sent, [query], "{leaf}: the read only");
    }
    // read as raw:255
    let mut status = block(STATUS);
    status[0x07] = 0xff;
    let (mut cam, log) = model(recorded().buffer(6, status).answer(0x04, 0x3e84, &unset));
    cam.read("status", &Ctx::none()).unwrap();
    let e = cam
        .apply(
            "power_on.settings.exposure.mode",
            &json!("auto"),
            &Ctx::none(),
        )
        .unwrap_err();
    assert!(e.to_string().contains("set exposure.region first"), "{e}");
    assert!(payloads(&log).is_empty(), "no 0x3e44");
}

/// `null` puts back the "not set" of the leaf's group (capture 08): `ff`, and for the exposure
/// group `ff` at byte 6 and `80` at byte 8 (byte 7 stays); every other byte stays as read.
#[test]
fn a_null_start_setting_writes_the_unset_pattern_of_its_group() {
    let t1 = hex(MEASURED_T1);
    let rows: &[(&str, &[(usize, u8)])] = &[
        ("power_on.settings.tracking.profile", &[(1, 0xff)]),
        ("power_on.settings.focus.mode", &[(2, 0xff)]),
        ("power_on.settings.exposure.mode", &[(6, 0xff), (8, 0x80)]),
        ("power_on.settings.image.white_balance.auto", &[(13, 0xff)]),
        ("power_on.settings.image.contrast", &[(20, 0xff)]),
        ("power_on.settings.image.saturation", &[(21, 0xff)]),
        ("power_on.settings.image.sharpness", &[(22, 0xff)]),
        ("power_on.settings.image.hue", &[(23, 0xff)]),
    ];
    for (leaf, unset) in rows {
        let (_, written) = write_start(&t1, leaf, Value::Null);
        let mut want = t1.clone();
        for (at, b) in *unset {
            want[*at] = *b;
        }
        assert_eq!(written, want, "{leaf} = null");
    }
    // the session's own restore: every group back to not set gives the unset block again
    let mut block = t1;
    for (leaf, _) in rows {
        block = write_start(&block, leaf, Value::Null).1;
    }
    let unset = hex(UNSET_BLOCK);
    for i in [1, 2, 6, 8, 13, 20, 21, 22, 23] {
        assert_eq!(block[i], unset[i], "byte {i}");
    }
}

/// The block's tracking profile is not the live one: sport is `01` there (applied as sport
/// at power-on, measured 2026-12-05), `02` live; standard `00` (capture 08b). headroom has no
/// block value: the description refuses it, and the model sends nothing for it.
#[test]
fn the_start_profile_has_the_block_encoding() {
    use obsbot_proto::validate::{Fit, check_value};
    let unset = hex(UNSET_BLOCK);
    let leaf = "power_on.settings.tracking.profile";
    assert_eq!(write_start(&unset, leaf, json!("sport")).1[1], 0x01);
    assert_eq!(write_start(&unset, leaf, json!("standard")).1[1], 0x00);
    let (cam, _) = model(recorded());
    let s = &cam.description().settings[leaf];
    assert!(check_value(s, &json!("headroom"), Fit::Write).is_err());
    let (mut cam, log) = model(recorded().answer(0x04, 0x3e84, &unset));
    assert!(cam.apply(leaf, &json!("headroom"), &Ctx::none()).is_err());
    assert!(log.sent().is_empty(), "nothing sent, not even the read");
}

/// The start white balance is read and cleared only (1.5.0-rc.2 check, 2026-12-05: a block
/// with manual white balance at 5000 K made the camera apply none of the start settings at
/// power-on, 3800 K applied; which temperatures the firmware takes is unknown). A `set` of
/// either mode value or of a temperature is refused as read-only before anything is sent,
/// `null` on the mode passes (and writes `ff` at byte 13, the null test above); the model
/// itself sends nothing for a value, not even the read of the block.
#[test]
fn the_start_white_balance_is_only_cleared() {
    use obsbot_proto::state::{Patch, State};
    use obsbot_proto::validate::validate_set;
    let auto = "power_on.settings.image.white_balance.auto";
    let temperature = "power_on.settings.image.white_balance.temperature";
    let (cam, _) = model(recorded());
    let desc = cam.description().clone();
    let state = State::new(true);
    let patch = |leaf: &str, v: &Value| {
        let mut p = serde_json::Map::new();
        p.insert(leaf.to_string(), v.clone());
        Patch(p)
    };
    for (leaf, value) in [
        (auto, json!(false)),
        (auto, json!(true)),
        (temperature, json!(3800)),
        (temperature, json!(5000)),
        (temperature, Value::Null),
    ] {
        let refusal = validate_set(&desc, &state, &patch(leaf, &value)).unwrap_err();
        assert_eq!(
            refusal.code,
            obsbot_proto::ErrorCode::Invalid,
            "{leaf} = {value}"
        );
        assert!(refusal.message.contains("read-only"), "{}", refusal.message);
    }
    assert!(validate_set(&desc, &state, &patch(auto, &Value::Null)).is_ok());
    let unset = hex(UNSET_BLOCK);
    for (leaf, value) in [(auto, json!(false)), (temperature, json!(3800))] {
        let (mut cam, log) = model(recorded().answer(0x04, 0x3e84, &unset));
        assert!(cam.apply(leaf, &value, &Ctx::none()).is_err(), "{leaf}");
        assert!(log.sent().is_empty(), "{leaf}: nothing sent");
    }
}

/// A start pose set after a settings write keeps the settings: `power_on.set_pose` writes the
/// block it reads back unchanged (4.4).
#[test]
fn a_start_pose_after_a_settings_write_keeps_the_settings() {
    let unset = hex(UNSET_BLOCK);
    let (_, written) = write_start(&unset, "power_on.settings.image.hue", json!(45));
    let (mut cam, log) = model(recorded().answer(0x04, 0x3e84, &written));
    let p = json!({"pose": {"pan": 0, "tilt": 0, "zoom": 1}});
    let p = p.as_object().unwrap().clone();
    cam.act(
        "power_on.set_pose",
        &p,
        &obsbot_proto::State::new(true),
        &Ctx::none(),
    )
    .unwrap();
    let sent = payloads(&log);
    assert_eq!(sent.len(), 2, "0x3ec4, then 0x3e44");
    assert_eq!(sent[1], written);
    assert_eq!(sent[1][23], 45);
}

/// A patch with several `power_on.settings.*` leaves writes the block once per leaf, and the
/// camera answers no `0x3e44`: the read for the next leaf keeps the settle gap to the write
/// before it, or it could read the block from before that write and put its old byte back
/// (the camera shows a write 0.5 s after it, measured 2026-12-05; sooner was not measured).
/// The first read of a model waits for nothing.
#[test]
fn a_second_start_write_reads_the_block_only_after_the_settle_gap() {
    use obsbot_device::family::link::Timing;
    use obsbot_device::models::tiny2lite::model::{SELECTORS, Tiny2Lite};
    use obsbot_device::transport::checked::classify;
    use obsbot_device::transport::replay::Sent;
    use std::time::{Duration, Instant};
    let gap = Duration::from_millis(250);
    let timing = Timing {
        settle_gap: gap,
        ..Timing::instant()
    };
    let replay = recorded().answer(0x04, 0x3e84, &hex(UNSET_BLOCK));
    let log = replay.log();
    let mut cam = Tiny2Lite::checked(replay, seq(1), timing);
    // the live focus region the mode fills its group from (a read sends nothing)
    cam.read("status", &Ctx::none()).unwrap();
    let mut apply = |leaf: &str, value: Value| {
        let start = Instant::now();
        cam.apply(leaf, &value, &Ctx::none()).unwrap();
        start.elapsed()
    };
    let first = apply("power_on.settings.focus.mode", json!("continuous"));
    let second = apply("power_on.settings.focus.region", json!("global"));
    let third = apply("power_on.start.mode", json!("close_up"));
    assert!(first < gap, "no write before it: read at once");
    assert!(second >= gap - Duration::from_millis(5), "{second:?}");
    assert!(third >= gap - Duration::from_millis(5), "{third:?}");
    // two reads, two writes, alternating: each write is built from its own read
    let sent: Vec<bool> = log
        .sent()
        .into_iter()
        .map(|s| match s {
            Sent::Xu { selector, data } => matches!(
                classify(&SELECTORS, selector, &data).unwrap(),
                obsbot_device::contract::Frame::Query { .. }
            ),
            Sent::Ctrl { .. } => panic!("no UVC control"),
        })
        .collect();
    assert_eq!(sent, [true, false, true, false, true, false]);
}

/// The start pose reads the block like a settings write does: after one it keeps the gap too.
#[test]
fn a_start_pose_after_a_start_write_keeps_the_settle_gap() {
    use obsbot_device::family::link::Timing;
    use obsbot_device::models::tiny2lite::model::Tiny2Lite;
    use std::time::{Duration, Instant};
    let gap = Duration::from_millis(250);
    let timing = Timing {
        settle_gap: gap,
        ..Timing::instant()
    };
    let replay = recorded().answer(0x04, 0x3e84, &hex(UNSET_BLOCK));
    let mut cam = Tiny2Lite::checked(replay, seq(1), timing);
    cam.apply("power_on.settings.image.hue", &json!(45), &Ctx::none())
        .unwrap();
    let p = json!({"pose": {"pan": 0, "tilt": 0, "zoom": 1}});
    let p = p.as_object().unwrap().clone();
    let start = Instant::now();
    cam.act(
        "power_on.set_pose",
        &p,
        &obsbot_proto::State::new(true),
        &Ctx::none(),
    )
    .unwrap();
    assert!(start.elapsed() >= gap - Duration::from_millis(5));
}
