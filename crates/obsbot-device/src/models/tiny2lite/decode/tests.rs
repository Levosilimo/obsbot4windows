use super::*;

fn hex60(s: &str) -> [u8; 60] {
    let mut b = [0u8; 60];
    let d = hex::decode(s).unwrap();
    b[..d.len()].copy_from_slice(&d);
    b
}

/// The status block of a camera read in captures 05, 06 and 07 before any change.
const BLOCK: &str = "2701000121000101010188ff000101000003000001002100000103000000001e00031000020000000000000000000000000000000000000000000000";

/// The leaves whose value differs between two decoded blocks.
fn changed(a: &Values, b: &Values) -> Vec<(String, Value)> {
    b.iter()
        .filter(|(k, v)| a.get(*k) != Some(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

#[test]
fn a_recorded_status_block_decodes_leaf_by_leaf() {
    let v = status(&hex60(BLOCK));
    let want = json!({
        "asleep": false,
        "audio.auto_gain": true,
        "audio.in_sleep": false,
        "audio.noise_reduction": "weak",
        "exposure.anti_flicker": "50hz",
        "exposure.hdr": true,
        "exposure.region": "face",
        "focus.region": "face",
        "image.frame_rate": 30,
        "image.mirror": false,
        "led.brightness": 3,
        "power_on.mode": "static",
        "sleep.auto.enabled": false,
        "sleep.auto.seconds": 120,
        "sleep.background": "black",
        "sleep.background_mirror": false,
        "sleep.wake_zoom": 1.99,
        "tracking.mode": "static",
        "tracking.profile": "sport",
        "zoom.field_of_view": "custom",
    });
    assert_eq!(serde_json::to_value(&v).unwrap(), want);
}

#[test]
fn each_recorded_change_shows_in_its_own_leaf_only() {
    let base = status(&hex60(BLOCK));
    let with = |at: usize, byte: u8| {
        let mut b = hex60(BLOCK);
        b[at] = byte;
        status(&b)
    };
    // capture 05: mirror on (short 14 01 01), status 0x13
    assert_eq!(
        changed(&base, &with(0x13, 1)),
        [("image.mirror".to_string(), json!(true))]
    );
    // capture 07: LED 2, 1, 0 (short 1a 01 <v>), status 0x21
    for led in [2u8, 1, 0] {
        assert_eq!(
            changed(&base, &with(0x21, led)),
            [("led.brightness".to_string(), json!(led))]
        );
    }
    // capture 06: microphone while asleep on (0x10), noise reduction medium, strong, off
    // (0x08), automatic gain off (0x19)
    assert_eq!(
        changed(&base, &with(0x10, 1)),
        [("audio.in_sleep".to_string(), json!(true))]
    );
    for (byte, name) in [(2u8, "medium"), (3, "strong"), (0, "off")] {
        assert_eq!(
            changed(&base, &with(0x08, byte)),
            [("audio.noise_reduction".to_string(), json!(name))]
        );
    }
    assert_eq!(
        changed(&base, &with(0x19, 0)),
        [("audio.auto_gain".to_string(), json!(false))]
    );
    // capture 09: field of view wide, medium, narrow (status 0x11)
    for (byte, name) in [(0u8, "wide"), (1, "medium"), (2, "narrow")] {
        assert_eq!(
            changed(&base, &with(0x11, byte)),
            [("zoom.field_of_view".to_string(), json!(name))]
        );
    }
}

#[test]
fn auto_sleep_is_one_word_with_the_sign_as_the_switch() {
    // capture 02: 600 s on (short 0b 02 58 02), 30 s on, then off with 120 s kept (88 ff)
    let word = |lo: u8, hi: u8| {
        let mut b = hex60(BLOCK);
        b[0x0a] = lo;
        b[0x0b] = hi;
        let v = status(&b);
        (
            v["sleep.auto.enabled"].clone(),
            v["sleep.auto.seconds"].clone(),
        )
    };
    assert_eq!(word(0x58, 0x02), (json!(true), json!(600)));
    assert_eq!(word(0x1e, 0x00), (json!(true), json!(30)));
    assert_eq!(word(0x88, 0xff), (json!(false), json!(120)));
}

#[test]
fn unknown_status_values_are_raw_never_a_neighbour() {
    let mut b = hex60(BLOCK);
    b[0x02] = 2; // asleep
    b[0x11] = 4; // field of view
    b[0x18] = 2; // tracking mode 2 / 9
    b[0x1c] = 9;
    b[0x1b] = 2; // sleep background
    b[0x20] = 0x29; // power-on mode 2 / 9
    b[0x24] = 7; // profile
    let v = status(&b);
    assert_eq!(v["asleep"], json!("raw:2"));
    assert_eq!(v["zoom.field_of_view"], json!("raw:4"));
    assert_eq!(v["tracking.mode"], json!("raw:521"));
    assert_eq!(v["sleep.background"], json!("raw:2"));
    assert_eq!(v["power_on.mode"], json!("raw:41"));
    assert_eq!(v["tracking.profile"], json!("raw:7"));
}

#[test]
fn every_tracking_mode_reads_from_its_status_pair() {
    for (name, [m, n]) in MODE_PAIRS {
        let mut b = hex60(BLOCK);
        b[0x18] = m;
        b[0x1c] = n;
        assert_eq!(status(&b)["tracking.mode"], json!(name));
        let mut b = hex60(BLOCK);
        b[0x20] = m << 4 | n;
        assert_eq!(status(&b)["power_on.mode"], json!(name), "{name}");
    }
}

#[test]
fn the_recorded_0x0104_answer_decodes() {
    // capture 01: gestures target lock, zoom and dynamic zoom on, ratio 2.0, hand right
    let v = gestures(&hex::decode("000000010101001400020000").unwrap()).unwrap();
    assert_eq!(
        serde_json::to_value(&v).unwrap(),
        json!({
            "gestures.direction_change": false,
            "gestures.dynamic_zoom": true,
            "gestures.target_lock": true,
            "gestures.zoom": true,
            "gestures.zoom_ratio": 2,
            "gimbal.invert": false,
            "hand.side": "right",
            "zone.enabled": false,
        })
    );
    assert!(gestures(&[0; 11]).is_none(), "short");
    let mut d = hex::decode("000000010101001400020000").unwrap();
    d[2] = 1;
    d[10] = 1;
    d[11] = 1;
    let v = gestures(&d).unwrap();
    assert_eq!(
        (&v["hand.side"], &v["zone.enabled"], &v["gimbal.invert"]),
        (&json!("left"), &json!(true), &json!(true))
    );
}

#[test]
fn the_sleep_turn_is_bit_0x40_of_byte_26() {
    // two answers measured 2026-12-03 (#328): settled (0x11) and in the descent (0x41)
    let settled =
        hex::decode("0bff0f08cc270000".to_owned() + "0000d6ff00000c08000000000101110000000000")
            .unwrap();
    let mut turning = settled.clone();
    turning[26] = 0x41;
    assert!(!sleep_turn(&settled));
    assert!(sleep_turn(&turning));
    assert!(!sleep_turn(&settled[..26]), "a short answer is no turn");
}

#[test]
fn the_live_pose_reads_in_the_units_of_4_2() {
    // a 0x0043 answer of a Tiny 2 Lite in its sleep pose (measured): pan -0.3, tilt -85
    let sleep_pose =
        hex::decode("38004e24043000003321e1ff0000cf00fafffd20010000000101110000000000").unwrap();
    let v = pose(&sleep_pose).unwrap();
    assert_eq!(
        (&v["gimbal.pan"], &v["gimbal.tilt"]),
        (&json!(-0.3), &json!(-85))
    );
    // asymmetric: pitch +15.00 (down) and yaw +20.00 (left) read as tilt -15, pan +20
    let mut d = [0u8; 12];
    d[8..10].copy_from_slice(&1500i16.to_le_bytes());
    d[10..12].copy_from_slice(&2000i16.to_le_bytes());
    let v = pose(&d).unwrap();
    assert_eq!(
        (&v["gimbal.pan"], &v["gimbal.tilt"]),
        (&json!(20), &json!(-15))
    );
    // pitch 0 reads as tilt 0, not -0
    let v = pose(&[0u8; 12]).unwrap();
    assert_eq!(serde_json::to_string(&v["gimbal.tilt"]).unwrap(), "0");
    assert!(pose(&[0u8; 11]).is_none());
}

#[test]
fn the_recorded_zoom_answers_decode() {
    // capture 04: ae473140 is 2.77, cdcccc3f is 1.6
    assert_eq!(
        zoom(&hex::decode("ae473140").unwrap()).unwrap()["zoom.factor"],
        json!(2.77)
    );
    assert_eq!(
        zoom(&hex::decode("cdcccc3f").unwrap()).unwrap()["zoom.factor"],
        json!(1.6)
    );
    assert!(zoom(&[0, 0, 0xc0, 0x7f]).is_none(), "NaN");
    assert!(zoom(&[1, 2]).is_none());
}

#[test]
fn the_target_box_and_a_camera_without_a_target() {
    let mut d = vec![1, 1, 1, 1, 0, 0];
    for x in [0.25f32, 0.5, 0.75, 1.0] {
        d.extend(x.to_le_bytes());
    }
    let v = target(&d);
    assert_eq!(v["tracking.target.detected"], json!(true));
    assert_eq!(
        v["tracking.target.box"],
        json!({"left": 0.25, "top": 0.5, "right": 0.75, "bottom": 1})
    );
    d[2] = 0;
    assert_eq!(target(&d)["tracking.target.detected"], json!(false));
    assert_eq!(target(&[0]), no_target(), "the single 00 of no target");
    assert_eq!(no_target()["tracking.target.box"], Value::Null);
}

#[test]
fn framing_readbacks() {
    assert_eq!(framing("tracking.speed", &[4]), Some(json!("very_fast")));
    assert_eq!(framing("tracking.speed", &[6]), Some(json!("raw:6")));
    assert_eq!(framing("framing.auto_zoom", &[1]), Some(json!(true)));
    assert_eq!(framing("framing.size", &[5]), Some(json!("big_close_up")));
    // a camera nobody set reports 10, 30 or 50 (#98); after a write the index
    for (byte, name) in [
        (10u8, "slow"),
        (0, "slow"),
        (30, "medium"),
        (1, "medium"),
        (50, "fast"),
        (2, "fast"),
    ] {
        assert_eq!(framing("framing.zoom_speed", &[byte]), Some(json!(name)));
    }
    assert_eq!(framing("framing.zoom_speed", &[7]), Some(json!("raw:7")));
    assert_eq!(
        framing("framing.offset.x", &0.1f32.to_le_bytes()),
        Some(json!(0.1))
    );
    assert_eq!(
        framing("framing.offset.y", &(-0.05f32).to_le_bytes()),
        Some(json!(-0.05))
    );
    assert_eq!(framing("framing.part", &[2]), Some(json!("lower_body")));
    assert_eq!(framing("framing.part", &[]), None, "empty answer");
    assert_eq!(framing("zoom.factor", &[1]), None, "not a framing leaf");
}

#[test]
fn focus_volume_and_the_audio_interface() {
    let mut d = 3u32.to_le_bytes().to_vec();
    d.extend(40u32.to_le_bytes());
    let v = focus(&d).unwrap();
    assert_eq!(
        (&v["focus.mode"], &v["focus.position"]),
        (&json!("manual"), &json!(40))
    );
    let mut d = 9u32.to_le_bytes().to_vec();
    d.extend(0u32.to_le_bytes());
    assert_eq!(focus(&d).unwrap()["focus.mode"], json!("raw:9"));
    assert!(focus(&[1, 0, 0, 0]).is_none());
    assert_eq!(volume(&[0x37, 0x00]), Some(json!(55)));
    assert_eq!(volume(&[0x37]), None);
    let mut usb = Usb {
        vendor: "3564".into(),
        product: "fef9".into(),
        product_name: None,
        bcd_device: "0510".into(),
        path: "3-2".into(),
        serial_present: false,
        interfaces: vec!["0e".into(), "0e".into(), "01".into(), "01".into()],
        extension_units: vec![],
    };
    assert_eq!(audio_enabled(&usb), json!(true));
    usb.interfaces.truncate(2);
    assert_eq!(audio_enabled(&usb), json!(false));
}

#[test]
fn uvc_values() {
    assert_eq!(uvc("exposure.mode", 1), json!("manual"));
    assert_eq!(uvc("exposure.mode", 3), json!("auto"));
    assert_eq!(uvc("exposure.mode", 0), json!("auto"));
    assert_eq!(uvc("exposure.mode", 2), json!("raw:2"));
    assert_eq!(uvc("exposure.time", 330), json!(33000));
    assert_eq!(uvc("image.white_balance.auto", 1), json!(true));
    assert_eq!(uvc("image.white_balance.auto", 5), json!("raw:5"));
    assert_eq!(uvc("image.brightness", 42), json!(42));
}

#[test]
fn the_recorded_zone_answers_decode_in_the_units_of_4_2() {
    // capture 11: pan -100..100, pitch -30..30, follow off, return pose 0/0/1
    let v = zone(
        &hex::decode("0000c8c2").unwrap(),
        &hex::decode("0000c842").unwrap(),
        &hex::decode("0000f0c1").unwrap(),
        &hex::decode("0000f041").unwrap(),
        &[0],
        &hex::decode("000000000000000000000000000000000000803f00000000").unwrap(),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&v).unwrap(),
        json!({
            "zone.area.pan": {"max": 100, "min": -100},
            "zone.area.tilt": {"max": 30, "min": -30},
            "zone.follow": false,
            "zone.return": {"pan": 0, "tilt": 0, "zoom": 1},
        })
    );
    // asymmetric: pitch -10..30 (positive down) is tilt -30..10
    let v = zone(
        &(-45f32).to_le_bytes(),
        &45f32.to_le_bytes(),
        &(-10f32).to_le_bytes(),
        &30f32.to_le_bytes(),
        &[1],
        &hex::decode("000000000000a0410000a0c0000000000000803f00000000").unwrap(),
    )
    .unwrap();
    assert_eq!(v["zone.area.tilt"], json!({"min": -30, "max": 10}));
    assert_eq!(v["zone.return"], json!({"pan": 20, "tilt": 5, "zoom": 1}));
    assert_eq!(v["zone.follow"], json!(true));
}

#[test]
fn the_recorded_hand_answers_decode() {
    // capture 11: area yaw -45..45, pitch -30..30, both axes on; no return pose (lead -1)
    let area = hex::decode("000034c2000034420000f0c10000f041ffffffff00050101").unwrap();
    let none = hex::decode("ffffffff0000000000000000000000000000803f00000000").unwrap();
    let v = hand(&area, &none).unwrap();
    assert_eq!(
        serde_json::to_value(&v).unwrap(),
        json!({
            "hand.area.pan": {"max": 45, "min": -45},
            "hand.area.tilt": {"max": 30, "min": -30},
            "hand.return": null,
        })
    );
    // asymmetric pitch -10..30 is tilt -30..10; a set return pose
    let mut area2 = area.clone();
    area2[8..12].copy_from_slice(&(-10f32).to_le_bytes());
    area2[22] = 0;
    let set = hex::decode("000000000000a0410000a0c0000000000000803f00000000").unwrap();
    let v = hand(&area2, &set).unwrap();
    assert_eq!(v["hand.area.tilt"], json!({"min": -30, "max": 10}));
    assert_eq!(v["hand.return"], json!({"pan": 20, "tilt": 5, "zoom": 1}));
    assert!(
        hand(&area[..15], &none).is_none(),
        "the area needs 16 bytes"
    );
    assert_eq!(return_after(&2.5f32.to_le_bytes()), Some(json!(2.5)));
    assert_eq!(return_after(&[0, 0]), None);
}

#[test]
fn the_recorded_initial_state_decodes() {
    // capture 08: source 3 (own pose) pan -0.9, pitch -17.1 (tilt up 17.1), zoom 1.5; the
    // block with start mode normal and nothing else set
    let v = power_on(
        &hex::decode("03000000676666bfcdcc88c1000000000000c03f00000000").unwrap(),
        &hex::decode(
            "00ffffffffffffff80ffffffffffffff00000000ffffffff00000000000000000000000000000000",
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&v).unwrap(),
        json!({
            "power_on.start.mode": "normal",
            "power_on.start.pose": {"pan": -0.9, "tilt": 17.1, "zoom": 1.5},
            "power_on.start.source": "own",
            "power_on.settings.tracking.profile": null,
            "power_on.settings.focus.mode": null,
            "power_on.settings.focus.region": null,
            "power_on.settings.exposure.mode": null,
            "power_on.settings.exposure.region": null,
            "power_on.settings.exposure.compensation": null,
            "power_on.settings.image.white_balance.auto": null,
            "power_on.settings.image.white_balance.temperature": null,
            "power_on.settings.image.contrast": null,
            "power_on.settings.image.saturation": null,
            "power_on.settings.image.sharpness": null,
            "power_on.settings.image.hue": null,
        })
    );
}

fn settings(block: &str) -> Value {
    serde_json::to_value(start_settings(&hex::decode(block).unwrap())).unwrap()
}

/// #89: the block written for the camera session of 2026-12-05 and read back; a USB
/// re-plug applied each of these values (measured 2026-12-05).
const MEASURED_T1: &str =
    "fe010100000001000c3200100005d80e000000003c28462d00000000000000000000000000000000";

#[test]
fn the_measured_start_settings_decode() {
    assert_eq!(
        settings(MEASURED_T1),
        json!({
            "power_on.settings.tracking.profile": "sport",
            "power_on.settings.focus.mode": "continuous",
            "power_on.settings.focus.region": "global",
            "power_on.settings.exposure.mode": "auto",
            "power_on.settings.exposure.region": "global",
            "power_on.settings.exposure.compensation": 12,
            "power_on.settings.image.white_balance.auto": false,
            "power_on.settings.image.white_balance.temperature": 3800,
            "power_on.settings.image.contrast": 60,
            "power_on.settings.image.saturation": 40,
            "power_on.settings.image.sharpness": 70,
            "power_on.settings.image.hue": 45,
        })
    );
}

/// The blocks of capture 08b, one group set at a time by the vendor app, and the camera's
/// handler skipping a value whose group byte does not call for it: the block of seq 165 still
/// holds the focus region (byte 3) and the exposure region and compensation (bytes 7, 8) of
/// the earlier steps, with focus and exposure not set (bytes 2, 6 = ff), so they read null.
#[test]
fn the_start_settings_of_capture_08b_decode_and_stale_bytes_read_null() {
    let at = |block: &str, leaf: &str| settings(block)[leaf].clone();
    // seq 140: the tracking profile standard
    let b = "fe00ffffffffffff80ffffffffffffff00000000ffffffff00000000000000000000000000000000";
    assert_eq!(
        at(b, "power_on.settings.tracking.profile"),
        json!("standard")
    );
    assert_eq!(at(b, "power_on.settings.focus.mode"), Value::Null);
    // seq 149: continuous focus on the face
    let b = "feff01010000ffff80ffffffffffffff00000000ffffffff00000000000000000000000000000000";
    assert_eq!(at(b, "power_on.settings.focus.mode"), json!("continuous"));
    assert_eq!(at(b, "power_on.settings.focus.region"), json!("face"));
    assert_eq!(
        at(b, "power_on.settings.exposure.compensation"),
        Value::Null
    );
    // seq 157: automatic exposure on the face, compensation 12
    let b = "feffff01000001010c32001000ffffff00000000ffffffff00000000000000000000000000000000";
    assert_eq!(at(b, "power_on.settings.focus.region"), Value::Null);
    assert_eq!(at(b, "power_on.settings.exposure.mode"), json!("auto"));
    assert_eq!(at(b, "power_on.settings.exposure.region"), json!("face"));
    assert_eq!(at(b, "power_on.settings.exposure.compensation"), json!(12));
    assert_eq!(
        at(b, "power_on.settings.image.white_balance.temperature"),
        Value::Null
    );
    // seq 165: manual white balance 3800 K; bytes 3, 7 and 8 stale
    let b = "feffff010000ff010c3200100005d80e00000000ffffffff00000000000000000000000000000000";
    let v = settings(b);
    assert_eq!(
        v["power_on.settings.image.white_balance.auto"],
        json!(false)
    );
    assert_eq!(
        v["power_on.settings.image.white_balance.temperature"],
        json!(3800)
    );
    for gated in [
        "power_on.settings.focus.region",
        "power_on.settings.exposure.region",
        "power_on.settings.exposure.compensation",
    ] {
        assert_eq!(v[gated], Value::Null, "{gated}: its group is not set");
    }
    // seq 173, 181, 189, 197: contrast, saturation, sharpness, hue 60 in turn, the
    // white balance temperature stale behind byte 13 = ff
    for (i, b) in [
        "feffff010000ff010c32001000ffd80e000000003cffffff00000000000000000000000000000000",
        "feffff010000ff010c32001000ffd80e00000000ff3cffff00000000000000000000000000000000",
        "feffff010000ff010c32001000ffd80e00000000ffff3cff00000000000000000000000000000000",
        "feffff010000ff010c32001000ffd80e00000000ffffff3c00000000000000000000000000000000",
    ]
    .iter()
    .enumerate()
    {
        let v = settings(b);
        for (j, leaf) in START_IMAGE.iter().enumerate() {
            let want = if i == j { json!(60) } else { Value::Null };
            assert_eq!(v[*leaf], want, "{leaf} in block {i}");
        }
        assert_eq!(
            v["power_on.settings.image.white_balance.temperature"],
            Value::Null
        );
    }
}

/// Block bytes the camera stores but no measurement named: the manual modes read with
/// their names (Inferred from the handler, read name only), the automatic white balance as true, anything else
/// as raw:<n> (U-18), never as a neighbouring value.
#[test]
fn start_setting_bytes_without_a_measured_name() {
    let mut b = [0xffu8; 40];
    b[1] = 2; // the live sport byte is no block value
    b[2] = 0;
    b[6] = 0;
    b[13] = 0;
    b[20] = 101;
    let v = start_settings(&b);
    assert_eq!(v["power_on.settings.tracking.profile"], json!("raw:2"));
    assert_eq!(v["power_on.settings.focus.mode"], json!("manual"));
    assert_eq!(v["power_on.settings.focus.region"], Value::Null);
    assert_eq!(v["power_on.settings.exposure.mode"], json!("manual"));
    assert_eq!(v["power_on.settings.exposure.compensation"], Value::Null);
    assert_eq!(v["power_on.settings.image.white_balance.auto"], json!(true));
    assert_eq!(v["power_on.settings.image.contrast"], json!("raw:101"));
    b[6] = 1;
    b[8] = 0x80; // auto exposure with the compensation not set
    assert_eq!(
        start_settings(&b)["power_on.settings.exposure.compensation"],
        json!("raw:128")
    );
}

#[test]
fn start_modes_and_sources_by_byte() {
    let block = |b0: u8| {
        let mut b = vec![0xffu8; 40];
        b[0] = b0;
        b
    };
    let src = |lead: u32| {
        let mut d = lead.to_le_bytes().to_vec();
        for x in [0f32, 0.0, 0.0, 1.0, 0.0] {
            d.extend(x.to_le_bytes());
        }
        d
    };
    for (byte, name) in [
        (0x00u8, "normal"),
        (0xfe, "unset"),
        (2, "close_up"),
        // upper_body: applied at power-on (measured 2026-12-05)
        (1, "upper_body"),
        // U-18: a byte the vendor app never showed has no name, also when Linux wrote it
        // and it read back (static ff, headless 03, group 09 in 0.13.2)
        (0xff, "raw:255"),
        (3, "raw:3"),
        (9, "raw:9"),
        (7, "raw:7"),
        (8, "raw:8"),
        (4, "raw:4"),
    ] {
        assert_eq!(
            power_on(&src(3), &block(byte)).unwrap()["power_on.start.mode"],
            json!(name)
        );
    }
    assert_eq!(
        power_on(&src(3), &block(5)).unwrap()["power_on.start.mode"],
        json!("raw:5")
    );
    assert_eq!(
        power_on(&src(1), &block(0)).unwrap()["power_on.start.source"],
        json!("preset_1")
    );
    assert_eq!(
        power_on(&src(7), &block(0)).unwrap()["power_on.start.source"],
        json!("raw:7")
    );
    assert!(power_on(&src(3), &block(0)[..23]).is_none());
}

#[test]
fn a_recorded_view_decodes() {
    // capture 11: view 0 "Bereich1" at pan 0.2, tilt 0, zoom 1.48
    let v = view(
        0,
        &hex::decode("4265726569636831").unwrap(),
        &hex::decode("00000000cdcc4c3e0000000000000000a370bd3f00000000").unwrap(),
    )
    .unwrap();
    assert_eq!(
        v,
        json!({"id": 0, "name": "Bereich1", "pose": {"pan": 0.2, "tilt": 0, "zoom": 1.48}})
    );
}

fn entry(slot: u8) -> [u8; 60] {
    // read from a Tiny 2 Lite after writing pan 12.5, pitch -3.25, zoom 1.5, "t4ltest"
    let mut block = [0u8; 60];
    let read = hex::decode("00000000bbfee2049600644452736447567a64413d3d").unwrap();
    block[..read.len()].copy_from_slice(&read);
    block[1] = slot;
    block
}

#[test]
fn the_preset_list_reads_only_whole() {
    let v = presets(&[2, 2, 0], &[entry(2), entry(0)]).unwrap();
    assert_eq!(
        v["presets"],
        json!([
            {"slot": 0, "name": "t4ltest", "pose": {"pan": 12.5, "tilt": 3.3, "zoom": 1.5}},
            {"slot": 2, "name": "t4ltest", "pose": {"pan": 12.5, "tilt": 3.3, "zoom": 1.5}},
        ])
    );
    assert_eq!(presets(&[0], &[]).unwrap()["presets"], json!([]));
    assert!(
        presets(&[2, 0, 2], &[entry(0)]).is_none(),
        "one entry short"
    );
    let mut end = entry(2);
    end[0] = 2;
    assert!(
        presets(&[2, 0, 2], &[entry(0), end]).is_none(),
        "an entry that does not decode"
    );
    assert!(
        presets(&[2, 0, 2], &[entry(0), entry(1)]).is_none(),
        "a slot the list does not name"
    );
}

#[test]
fn on_air_is_one_sample() {
    let v = on_air(&OnAir {
        active: true,
        apps: vec!["firefox".into()],
    });
    assert_eq!(v["on_air.active"], json!(true));
    assert_eq!(v["on_air.apps"], json!([{"name": "firefox"}]));
}

#[test]
fn identity_answers() {
    // capture 01: 0x0408 answers 04 07 02 06, shown as 6.2.7.4
    assert_eq!(
        firmware(&hex::decode("0407020600000000").unwrap()).as_deref(),
        Some("6.2.7.4")
    );
    assert_eq!(firmware(&[1, 2]), None);
    // synthetic serial (identity answers are never fixtures)
    assert_eq!(
        serial(b"EXAMPLE0000001\0\0").as_deref(),
        Some("EXAMPLE0000001")
    );
    assert_eq!(serial(b"\0\0"), None);
    assert_eq!(serial(&[0xff, 0xfe]), None);
}

#[test]
fn tilt_ranges_swap_and_flip_both_ways() {
    assert_eq!(tilt_to_pitch_range((-30.0, 10.0)), (-10.0, 30.0));
    assert_eq!(pitch_to_tilt_range((-10.0, 30.0)), (-30.0, 10.0));
    assert_eq!(
        tilt_to_pitch_range((0.0, 30.0)).1.to_bits(),
        0,
        "no -0 on the wire"
    );
    assert_eq!(pitch_to_tilt_range((-30.0, 0.0)).0.to_bits(), 0);
}

#[test]
fn tables_name_each_byte_once_except_the_two_hand_bytes() {
    for table in [
        &PROFILE[..],
        &SPEED,
        &FRAMING_SIZE,
        &ZOOM_SPEED,
        &PART,
        &FIELD_OF_VIEW,
        &NOISE_REDUCTION,
        &ANTI_FLICKER,
        &REGION,
        &SLEEP_BACKGROUND,
        &HAND_SIDE,
        &FOCUS_MODE,
        &START_MODE,
    ] {
        for (name, byte) in table {
            assert_eq!(named(table, *byte), json!(name));
        }
    }
    // U-18: only the start modes the vendor app confirms have a name (raw:<n>)
    assert_eq!(named(&START_MODE, 7), json!("raw:7"));
    assert_eq!(named(&START_MODE, 0xff), json!("raw:255"));
    assert_eq!(mode_pair("close_up"), Some([2, 2]));
    assert_eq!(mode_pair("off"), None);
}
