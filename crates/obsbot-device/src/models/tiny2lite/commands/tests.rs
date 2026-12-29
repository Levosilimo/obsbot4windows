use super::*;

/// Building with the captured sequence number must reproduce the capture byte for
/// byte, which proves both CRCs; the rest of the buffer is zero padding.
fn assert_captured(built: [u8; FRAME_SIZE], captured: &str) {
    let captured = hex::decode(captured).unwrap();
    assert_eq!(built[..captured.len()], captured[..]);
    assert!(built[captured.len()..].iter().all(|b| *b == 0));
}

#[test]
fn sleep_and_wake_frames() {
    // The command and data are recorded (capture 13: 0xa0c2 with 01000000 on sleep, 00000000
    // on wake), but these two frames, with their sequence numbers and CRCs, are not
    // recorded.
    assert_captured(
        sleep(false, 0xa5),
        "aa25a5000c005fef0a02c2a00400be0700000000",
    );
    assert_captured(
        sleep(true, 0x42),
        "aa2542000c00ea630a02c2a00400bffb01000000",
    );
}

#[test]
fn gestures_match_capture() {
    assert_captured(
        gesture(Gesture::TargetLock, true, 0x4d),
        "aa254d000c00399e0a04c430010027ff01",
    );
    assert_captured(
        gesture(Gesture::TargetLock, false, 0x23),
        "aa2523000c005bd50a04c4300100e63f00",
    );
    assert_captured(
        gesture(Gesture::Zoom, true, 0x4c),
        "aa254c000c00c85b0a044431010027ff01",
    );
    assert_captured(
        gesture(Gesture::DynamicZoom, false, 0x48),
        "aa2548000c00084f0a0444330100e63f00",
    );
    assert_captured(
        gesture(Gesture::DirectionChange, true, 0x49),
        "aa2549000c00384a0a04c433010027ff01",
    );
}

#[test]
fn gesture_zoom_ratio_matches_capture() {
    assert_captured(
        gesture_zoom_ratio(2.0, 0x56).unwrap(),
        "aa2556000c00a9ef0a0444320400bff700000040",
    );
    assert!(gesture_zoom_ratio(4.5, 0).is_err());
}

#[test]
fn tracking_speed_hand_and_invert_frames() {
    // The two tracking_speed frames (seq 0x20, 0x21) are not recorded; capture 11 records
    // the same command with data 00 / 02 at other sequence numbers. The hand_side and
    // invert frames are byte for byte from captures 11 and 05.
    assert_captured(
        tracking_speed(TrackingSpeed::Standard, 0x20),
        "aa2520000c00abcb0a04c40c0100e63f00",
    );
    assert_captured(
        tracking_speed(TrackingSpeed::Sport, 0x21),
        "aa2521000c00fa0e0a04c40c010067fe02",
    );
    assert_captured(
        hand_side(HandSide::Left, 0x0186),
        "aa2586010c00a11a0a044422010027ff01",
    );
    assert_captured(
        hand_side(HandSide::Right, 0x0187),
        "aa2587010c00f0df0a0444220100e63f00",
    );
    assert_captured(invert(true, 0x5b), "aa255b000c00a8130a04843b010027ff01");
    assert_captured(invert(false, 0x5c), "aa255c000c0019c90a04843b0100e63f00");
}

#[test]
fn zone_tracking_matches_capture() {
    // the frame of capture 11; nothing follows it
    assert_captured(
        zone_tracking(true, 0x0194),
        "aa2594010c00e15a0a04c408010027ff01",
    );
    assert_captured(
        zone_tracking(false, 0x0196),
        "aa2596010c0040900a04c4080100e63f00",
    );
}

#[test]
fn autofocus_mode_matches_capture() {
    // capture 12: global (seq 494), then face (seq 495)
    assert_captured(
        autofocus_mode(false, 494),
        "aa25ee010c00f1200a0202360400be0700000000",
    );
    assert_captured(
        autofocus_mode(true, 495),
        "aa25ef010c00a0e50a0202360400bffb01000000",
    );
}

#[test]
fn zone_area_matches_capture() {
    // capture 11, seq 430-433: the full area
    let frames = zone_area((-100.0, 100.0), (-30.0, 30.0), [430, 431, 432, 433]).unwrap();
    assert_captured(frames[0], "aa25ae010c0091b60a04044c040068560000c8c2");
    assert_captured(frames[1], "aa25af010c00a1b30a04844c040069f60000c842");
    assert_captured(frames[2], "aa25b0010c0030160a04044d04003b970000f0c1");
    assert_captured(frames[3], "aa25b1010c0000130a04844d04003a370000f041");
}

#[test]
fn hand_area_matches_capture() {
    // capture 11 (hand settings dialog, default area): pan -45..45, pitch -30..30
    let frames = hand_area((-45.0, 45.0), (-30.0, 30.0), [397, 398, 399, 400]).unwrap();
    for (f, hex) in frames.into_iter().zip([
        "aa258d010c00513e0a04442004002956000034c2",
        "aa258e010c00c0f10a04c420040028f600003442",
        "aa258f010c0031340a04442104003b970000f0c1",
        "aa2590010c0061510a04c42104003a370000f041",
    ]) {
        assert_captured(f, hex);
    }
    assert!(hand_area((10.0, -10.0), (-30.0, 30.0), [0; 4]).is_err());
    assert!(hand_area((-45.0, 45.0), (-30.0, 90.5), [0; 4]).is_err());
    assert!(hand_area((-45.0, 45.0), (-30.0, 30.0), [0; 4]).is_ok());
}

#[test]
fn one_area_axis_is_the_two_frames_of_that_axis() {
    // capture 11, seq 430-433 (zone) and 397-400 (hand): the same bytes as the whole area
    let zone = zone_area((-100.0, 100.0), (-30.0, 30.0), [430, 431, 432, 433]).unwrap();
    assert_eq!(
        area_axis(ZONE_PAN, (-100.0, 100.0), YAW_LIMITS, [430, 431]).unwrap(),
        [zone[0], zone[1]]
    );
    assert_eq!(
        area_axis(ZONE_PITCH, (-30.0, 30.0), PITCH_LIMITS, [432, 433]).unwrap(),
        [zone[2], zone[3]]
    );
    let hand = hand_area((-45.0, 45.0), (-30.0, 30.0), [397, 398, 399, 400]).unwrap();
    assert_eq!(
        area_axis(HAND_PAN, (-45.0, 45.0), YAW_LIMITS, [397, 398]).unwrap(),
        [hand[0], hand[1]]
    );
    assert_eq!(
        area_axis(HAND_PITCH, (-30.0, 30.0), PITCH_LIMITS, [399, 400]).unwrap(),
        [hand[2], hand[3]]
    );
    // the checks of the whole area, per axis
    assert!(
        area_axis(ZONE_PAN, (10.0, 10.0), YAW_LIMITS, [0, 1]).is_err(),
        "equal"
    );
    assert!(
        area_axis(ZONE_PAN, (10.0, -10.0), YAW_LIMITS, [0, 1]).is_err(),
        "inverted"
    );
    assert!(area_axis(ZONE_PAN, (-150.5, 0.0), YAW_LIMITS, [0, 1]).is_err());
    assert!(area_axis(ZONE_PITCH, (-90.0, 70.5), PITCH_LIMITS, [0, 1]).is_err());
    assert!(area_axis(ZONE_PITCH, (-90.0, 70.0), PITCH_LIMITS, [0, 1]).is_ok());
    assert!(area_axis(ZONE_PAN, (f32::NAN, 1.0), YAW_LIMITS, [0, 1]).is_err());
}

#[test]
fn hand_gimbal_matches_capture() {
    assert_captured(
        hand_gimbal(false, 396),
        "aa258c010c00e1390a04c4260100e63f00",
    );
    assert_captured(hand_gimbal(true, 402), "aa2592010c0081590a04c426010027ff01");
}

#[test]
fn hand_axes_and_return_time_use_the_firmware_ids() {
    // not captured
    let f = hand_pan(false, 1);
    assert_eq!((f[10..12].to_vec(), f[12], f[16]), (vec![0x44, 0x23], 1, 0));
    let f = hand_tilt(true, 1);
    assert_eq!((f[10..12].to_vec(), f[12], f[16]), (vec![0xc4, 0x23], 1, 1));
    let f = hand_return_after(2.5, 1).unwrap();
    assert_eq!(f[10..12], [0x44, 0x24]);
    assert_eq!(f[16..20], 2.5f32.to_le_bytes());
    assert!(hand_return_after(-1.0, 0).is_err());
    assert!(hand_return_after(f32::NAN, 0).is_err());
}

#[test]
fn hand_area_reset_sends_one_empty_frame_per_bound() {
    let ids: Vec<u16> = hand_area_reset([1, 2, 3, 4])
        .iter()
        .map(|f| {
            assert_eq!(f[12..14], [0, 0], "no data");
            u16::from_le_bytes([f[10], f[11]])
        })
        .collect();
    assert_eq!(ids, [0x25c4, 0x2604, 0x2644, 0x2684]);
}

#[test]
fn hand_return_go_and_reset_have_no_data() {
    for (f, command) in [
        (hand_return_go(9), 0x2584u16),
        (hand_return_reset(9), 0x2544),
    ] {
        assert_eq!(f[0..2], [0xaa, 0x25]);
        assert_eq!(f[10..12], command.to_le_bytes());
        assert_eq!(f[12..14], [0, 0], "data length 0");
        assert!(f[16..].iter().all(|b| *b == 0));
    }
}

#[test]
fn zone_return_go_has_no_data() {
    let f = zone_return_go(9);
    assert_eq!(f[0..2], [0xaa, 0x25]);
    assert_eq!(f[10..12], [0x44, 0x4f]);
    assert_eq!(f[12..14], [0, 0], "data length 0");
    assert!(f[16..].iter().all(|b| *b == 0));
}

#[test]
fn zone_area_rejects_what_the_gimbal_cannot_reach() {
    // an inverted or too wide area would leave the camera without a usable zone; pitch is the
    // camera's (down positive), so tilt -70 is pitch 70: below it the camera goes to sleep
    assert!(zone_area((10.0, -10.0), (-30.0, 30.0), [0; 4]).is_err());
    assert!(zone_area((-150.5, 100.0), (-30.0, 30.0), [0; 4]).is_err());
    assert!(zone_area((-100.0, 100.0), (-30.0, 70.5), [0; 4]).is_err());
    assert!(zone_area((-100.0, 100.0), (-90.5, 30.0), [0; 4]).is_err());
    assert!(zone_area((-150.0, 150.0), (-90.0, 70.0), [0; 4]).is_ok());
}

#[test]
fn zone_follow_matches_capture() {
    // capture 11 (seq 452 on, 476 off)
    assert_captured(zone_follow(true, 452), "aa25c4010c0033e90a04044e010027ff01");
    assert_captured(
        zone_follow(false, 476),
        "aa25dc010c00b3960a04044e0100e63f00",
    );
}

#[test]
fn exposure_and_factory_reset_match_capture() {
    assert_eq!(
        exposure_mode_select(ExposureMode::Global),
        [0x03, 0x01, 0x00]
    );
    assert_eq!(exposure_mode_select(ExposureMode::Face), [0x03, 0x01, 0x01]);
    assert_captured(factory_reset(0x0b), "aa250b000c00695e0a0202a8010027ff01");
}

#[test]
fn gimbal_pose_matches_capture() {
    assert_captured(
        gimbal_pose(None, Some(-30.0), 28).unwrap(),
        "aa251c000c000b250a0444640c000f1600007ac40000f0c100007ac4",
    );
    assert_captured(
        gimbal_pose(Some(0.0), Some(0.0), 33).unwrap(),
        "aa2521000c009a200a0444640c0004c400007ac40000000000000000",
    );
    assert_captured(
        gimbal_pose(Some(100.0), None, 87).unwrap(),
        "aa2557000c0078140a0444640c00297e00007ac400007ac40000c842",
    );
    assert!(gimbal_pose(None, None, 0).is_err());
    assert!(gimbal_pose(Some(f32::NAN), None, 0).is_err());
}

#[test]
fn gimbal_pose_rejects_what_the_camera_would_ignore() {
    // -1000 on the wire keeps the axis, so these would report success without moving it.
    // Pitch is the wire's (down positive): user tilt 90 up is pitch -90, -70 is pitch 70.
    assert!(gimbal_pose(Some(-1000.0), None, 0).is_err());
    assert!(gimbal_pose(Some(1000.0), None, 0).is_err());
    assert!(gimbal_pose(None, Some(-1000.0), 0).is_err());
    assert!(gimbal_pose(None, Some(1000.0), 0).is_err());
    assert!(gimbal_pose(Some(150.5), None, 0).is_err());
    assert!(gimbal_pose(Some(-150.5), None, 0).is_err());
    assert!(gimbal_pose(None, Some(-90.5), 0).is_err());
    assert!(
        gimbal_pose(None, Some(76.0), 0).is_err(),
        "below tilt -75 the camera goes to sleep"
    );
    assert!(gimbal_pose(None, Some(70.5), 0).is_err());
    assert!(gimbal_pose(None, Some(f32::INFINITY), 0).is_err());
    assert!(gimbal_pose(Some(150.0), Some(-90.0), 0).is_ok());
    assert!(gimbal_pose(Some(-150.0), Some(70.0), 0).is_ok());
}

/// Frames that no capture holds, built independently of this code (CRC-16/USB); the effect of
/// each was read back from a Tiny 2 Lite on firmware 6.2.8.1 (measured).
#[test]
fn framing_frames_hold_what_the_camera_read_back() {
    assert_captured(
        speed_mode(SpeedMode::VeryFast, 0x30),
        "aa2530000c000b9d0a0444090100e7fc04",
    );
    assert_captured(auto_zoom(true, 0x31), "aa2531000c001a590a04440a010027ff01");
    assert_captured(
        framing_size(FramingSize::BigCloseUp, 0x32),
        "aa2532000c008b960a04c40a0100263c05",
    );
    assert_captured(
        auto_zoom_speed(AutoZoomSpeed::Fast, 0x33),
        "aa2533000c007a530a04440b010067fe02",
    );
    assert_captured(
        part_mode(PartMode::LowerBody, 0x34),
        "aa2534000c001b810a048415010067fe02",
    );
    assert_captured(
        framing_offset(false, 0.1, 0x35).unwrap(),
        "aa2535000c00fb8c0a04c40b0400d445cdcccc3d",
    );
    assert_captured(
        framing_offset(true, -0.05, 0x36).unwrap(),
        "aa2536000c002b810a04440c0400b425cdcc4cbd",
    );
}

#[test]
fn framing_offset_is_refused_beyond_what_the_camera_clamps() {
    // the camera would clamp 0.2 to 0.16 and report success for something else
    assert!(framing_offset(false, 0.16, 0).is_ok());
    assert!(framing_offset(true, -0.16, 0).is_ok());
    assert!(framing_offset(false, 0.17, 0).is_err());
    assert!(framing_offset(true, -0.17, 0).is_err());
    assert!(framing_offset(false, f32::NAN, 0).is_err());
}

#[test]
fn tracking_speed_names_match_the_camera_values() {
    // 0x0cc4: 0 standard, 1 headroom, 2 sport (read back from 0x0d04); status byte 0x24 follows
    assert_eq!(TrackingSpeed::Headroom.to_u8(), 1);
    assert_eq!(TrackingSpeed::from_u8(1), Some(TrackingSpeed::Headroom));
    assert_eq!(TrackingSpeed::from_u8(3), None);
    assert_captured(
        tracking_speed(TrackingSpeed::Headroom, 0x40),
        "aa2540000c00a8750a04c40c010027ff01",
    );
}

/// The only captured frames of the milestone: the vendor app's joystick (0x6484, capture 10,
/// seq 272) and its zoom to 1.0 at speed 30 (0x6884, capture 11, seq 377).
#[test]
fn joystick_and_zoom_speed_match_capture() {
    // the vendor app's roll 0, pitch -0.6775, yaw -0.1693; obsbot4linux's pan is the yaw
    // negated while mirror and invert are both off, tilt the pitch negated
    let pan = -f32::from_bits(0xbe2d_8f30);
    let tilt = -f32::from_bits(0xbf2d_8f30);
    assert_captured(
        gimbal_rate(pan, tilt, false, false, 272).unwrap(),
        "aa2510010c00968a0a0484640c0089bb00000000308f2dbf308f2dbe",
    );
    assert_captured(
        zoom_to(30, 1.0, 377).unwrap(),
        "aa2579010c00451e0a0484680800db721e0000000000803f",
    );
}

#[test]
fn gimbal_rate_undoes_the_cameras_mirror_and_invert_flip() {
    // measured: the camera turns the yaw of 0x6484 around when exactly one of them is on
    let yaw = |mirror, invert| {
        let f = gimbal_rate(5.0, 3.0, mirror, invert, 0).unwrap();
        f32::from_le_bytes(f[16 + 8..16 + 12].try_into().unwrap())
    };
    assert_eq!(yaw(false, false), -5.0);
    assert_eq!(yaw(true, true), -5.0);
    assert_eq!(yaw(true, false), 5.0);
    assert_eq!(yaw(false, true), 5.0);
    // tilt never flips: pitch is down positive on the wire
    let f = gimbal_rate(0.0, 3.0, true, false, 0).unwrap();
    assert_eq!(
        f32::from_le_bytes(f[16 + 4..16 + 8].try_into().unwrap()),
        -3.0
    );
    assert!(gimbal_rate(178.0, -178.0, false, false, 0).is_ok());
    // 179 and up is "keep this axis" on the wire: success without a move
    assert!(gimbal_rate(179.0, 0.0, false, false, 0).is_err());
    assert!(gimbal_rate(0.0, -179.0, false, false, 0).is_err());
    assert!(gimbal_rate(181.0, 0.0, false, false, 0).is_err());
    assert!(gimbal_rate(0.0, f32::NAN, false, false, 0).is_err());
}

#[test]
fn moves_with_speed_hold_what_the_gimbal_did() {
    // pan 20 / tilt 10 at 5 deg/s arrived at 20.0 / 10.0 after 4 s (pitch is down positive)
    assert_captured(
        gimbal_pose_speed(Some(20.0), Some(-10.0), 5.0, 0x3a).unwrap(),
        "aa253a000c002b900a044465180005ba0000a0400000a0400000a04000007ac4000020c10000a041",
    );
    assert_captured(
        gimbal_pose_speed(Some(-30.0), None, 40.0, 0x3b).unwrap(),
        "aa253b000c007a550a04446518005de000002042000020420000204200007ac400007ac40000f0c1",
    );
    assert!(gimbal_pose_speed(Some(1.0), None, 0.5, 0).is_err());
    assert!(gimbal_pose_speed(Some(1.0), None, 181.0, 0).is_err());
    assert!(gimbal_pose_speed(None, None, 5.0, 0).is_err(), "no axis");
    assert!(gimbal_pose_speed(Some(151.0), None, 5.0, 0).is_err());
}

#[test]
fn gimbal_pose_time_matches_measurement() {
    // 2 s, pan 20 only: the kept axes send 0 ms, the yaw 2000 ms (measured, s4)
    let f = gimbal_pose_time(Some(20.0), None, 2000, 1).unwrap();
    assert_eq!(&f[10..12], &0x65c4u16.to_le_bytes());
    assert_eq!(
        hex::encode(&f[16..16 + 24]),
        "0000000000000000d007000000007ac400007ac40000a041"
    );
}

#[test]
fn gimbal_pose_time_gives_every_moved_axis_the_same_time() {
    // different times make the slower axis run past its target and not stop (measured);
    // so both axes carry the same ms, and a kept axis none
    let f = gimbal_pose_time(Some(10.0), Some(-5.0), 3000, 0).unwrap();
    let d = &f[16..16 + 24];
    let ms = |i: usize| i32::from_le_bytes(d[i * 4..i * 4 + 4].try_into().unwrap());
    assert_eq!((ms(0), ms(1), ms(2)), (0, 3000, 3000));
}

#[test]
fn gimbal_pose_time_refuses_what_the_camera_would_not_time() {
    assert!(gimbal_pose_time(Some(1.0), None, 499, 0).is_err());
    assert!(gimbal_pose_time(Some(1.0), None, 10_001, 0).is_err());
    assert!(gimbal_pose_time(None, None, 1000, 0).is_err(), "no axis");
    assert!(gimbal_pose_time(Some(151.0), None, 1000, 0).is_err());
}

#[test]
fn stop_and_zoom_frames() {
    assert_captured(gimbal_stop(0x38), "aa2538000c003a5b0a0404670000ffdb");
    assert_captured(zoom_stop(0x39), "aa2539000c007b9a0a04c4680000ffdb");
    assert_captured(
        zoom_to(30, 2.5, 0x3c).unwrap(),
        "aa253c000c005a4a0a0484680800e2921e00000000002040",
    );
    assert!(zoom_to(30, 4.5, 0).is_err() && zoom_to(0, 2.0, 0).is_err());
}

#[test]
fn short_commands() {
    // all ten AI modes, capture 11 (the decoder drops trailing zero bytes, so `160202` is
    // `16 02 02 00`): normal 160202, upper body 16020201, close-up 16020202, headless
    // 16020203, lower body 16020204, desk 16020500, whiteboard 16020400, hand 160203,
    // group 160201, static 1602
    assert_eq!(ai_mode(AiMode::Normal), [0x16, 0x02, 0x02, 0x00]);
    assert_eq!(ai_mode(AiMode::UpperBody), [0x16, 0x02, 0x02, 0x01]);
    assert_eq!(ai_mode(AiMode::CloseUp), [0x16, 0x02, 0x02, 0x02]);
    assert_eq!(ai_mode(AiMode::Headless), [0x16, 0x02, 0x02, 0x03]);
    assert_eq!(ai_mode(AiMode::LowerBody), [0x16, 0x02, 0x02, 0x04]);
    assert_eq!(ai_mode(AiMode::Desk), [0x16, 0x02, 0x05, 0x00]);
    assert_eq!(ai_mode(AiMode::Whiteboard), [0x16, 0x02, 0x04, 0x00]);
    assert_eq!(ai_mode(AiMode::Hand), [0x16, 0x02, 0x03, 0x00]);
    assert_eq!(ai_mode(AiMode::Group), [0x16, 0x02, 0x01, 0x00]);
    assert_eq!(ai_mode(AiMode::Static), [0x16, 0x02, 0x00, 0x00]);
    assert_eq!(auto_sleep(-120), [0x0b, 0x02, 0x88, 0xff]);
    assert_eq!(led(2).unwrap(), [0x1a, 0x01, 0x02]);
    assert!(led(4).is_err());
    // capture 12: HDR off 0101, on 010101
    assert_eq!(hdr(false), [0x01, 0x01, 0x00]);
    assert_eq!(hdr(true), [0x01, 0x01, 0x01]);
    // a short command, never a framed one: that arms the zone-Static flag (#79)
    assert_eq!(startup_go(), [0x00, 0x01, 0x01]);
}

#[test]
fn ai_mode_status_pairs_round_trip() {
    // from_status is a second table; the two must not drift apart
    for mode in AiMode::ALL {
        let [main, sub] = mode.to_bytes();
        assert_eq!(AiMode::from_status(main, sub), Some(*mode));
    }
}

/// Every value is the short command of the capture named; the decoder drops trailing zero
/// bytes, so `0a01` is `0a 01 00`.
#[test]
fn display_and_audio_short_commands_match_capture() {
    // capture 05: mirror on 140101, off 1401
    assert_eq!(mirror(true), [0x14, 0x01, 0x01]);
    assert_eq!(mirror(false), [0x14, 0x01, 0x00]);
    // capture 09: field of view medium 040101, narrow 040102, wide 0401
    assert_eq!(field_of_view(FieldOfView::Medium), [0x04, 0x01, 0x01]);
    assert_eq!(field_of_view(FieldOfView::Narrow), [0x04, 0x01, 0x02]);
    assert_eq!(field_of_view(FieldOfView::Wide), [0x04, 0x01, 0x00]);
    // capture 03: black 0e02, built-in image 0e020001, mirror on 0e020201, off 0e0202
    assert_eq!(
        sleep_background(SleepBackground::Black),
        [0x0e, 0x02, 0x00, 0x00]
    );
    assert_eq!(
        sleep_background(SleepBackground::Image),
        [0x0e, 0x02, 0x00, 0x01]
    );
    assert_eq!(sleep_background_mirror(true), [0x0e, 0x02, 0x02, 0x01]);
    assert_eq!(sleep_background_mirror(false), [0x0e, 0x02, 0x02, 0x00]);
    // capture 06: microphone while asleep on 130101, off 1301
    assert_eq!(mic_in_sleep(true), [0x13, 0x01, 0x01]);
    assert_eq!(mic_in_sleep(false), [0x13, 0x01, 0x00]);
    // capture 06: noise reduction medium 0a0102, strong 0a0103, off 0a01, weak 0a0101
    assert_eq!(noise_reduction(NoiseReduction::Medium), [0x0a, 0x01, 0x02]);
    assert_eq!(noise_reduction(NoiseReduction::Strong), [0x0a, 0x01, 0x03]);
    assert_eq!(noise_reduction(NoiseReduction::Off), [0x0a, 0x01, 0x00]);
    assert_eq!(noise_reduction(NoiseReduction::Weak), [0x0a, 0x01, 0x01]);
    // capture 06: auto gain off 1701, on 170101
    assert_eq!(auto_gain(false), [0x17, 0x01, 0x00]);
    assert_eq!(auto_gain(true), [0x17, 0x01, 0x01]);
    // capture 14: microphone disabled 1c01 (the capture holds only this direction)
    assert_eq!(microphone(false), [0x1c, 0x01, 0x00]);
}

#[test]
fn led_blink_and_wake_settings() {
    assert_eq!(led_blink(true), [0x18, 0x01, 0x01]);
    assert_eq!(led_blink(false), [0x18, 0x01, 0x00]);
    assert_eq!(wake_zoom(33).unwrap(), [0x15, 0x02, 0x64, 33]);
    assert!(wake_zoom(101).is_err());
    // 2.0x is the camera's own default (0x21 = 33), 4.0x is the end of the range
    assert_eq!(wake_zoom_percent(2.0).unwrap(), 33);
    assert_eq!(wake_zoom_percent(1.0).unwrap(), 0);
    assert_eq!(wake_zoom_percent(4.0).unwrap(), 100);
    assert!(wake_zoom_percent(4.1).is_err() && wake_zoom_percent(0.9).is_err());
    // main nibble, sub nibble: upper body is mode 2 / sub 1, the camera reads 0x21 back
    assert_eq!(default_work_mode(AiMode::Static), [0x19, 0x01, 0x00]);
    assert_eq!(default_work_mode(AiMode::UpperBody), [0x19, 0x01, 0x21]);
    assert_eq!(default_work_mode(AiMode::Group), [0x19, 0x01, 0x10]);
    assert_eq!(default_work_mode(AiMode::Hand), [0x19, 0x01, 0x30]);
    assert_eq!(default_work_mode(AiMode::Desk), [0x19, 0x01, 0x50]);
    assert_eq!(default_work_mode(AiMode::Whiteboard), [0x19, 0x01, 0x40]);
}

/// Frames built independently of this code (CRC-16/USB) for payloads whose effect was read
/// back from a Tiny 2 Lite on firmware 6.2.8.1 (measured): volume 0x37 read back as 55
/// ("standard"), mode 3 as 3, the point (0.3, 0.4) as sent with the camera in single autofocus.
/// No capture holds these, so there is none to compare with.
#[test]
fn audio_and_focus_frames_hold_what_the_camera_read_back() {
    assert_captured(
        audio_volume(0x37, 0x10).unwrap(),
        "aa2510000c00d8f00a0202810200e8363700",
    );
    assert!(audio_volume(101, 0).is_err());
    assert_captured(
        autofocus_mode_select(AutofocusMode::Manual, 0x11),
        "aa2511000c0079420a0242340400be4303000000",
    );
    assert_captured(
        focus_point(0.3, 0.4, 0x12).unwrap(),
        "aa2512000c00188d0a0282351400e5fb9a99993ecdcccc3e010000006400000064000000",
    );
    assert!(focus_point(1.1, 0.5, 0).is_err());
    assert!(focus_point(0.5, f32::NAN, 0).is_err());
}

#[test]
fn a_documented_limit_is_accepted_and_one_past_it_is_not() {
    assert!(led(3).is_ok(), "LED brightness is 0-3");
    assert!(wake_zoom(100).is_ok(), "wake-up zoom is 0-100 percent");
    assert!(audio_volume(100, 0).is_ok(), "microphone volume is 0-100");
    assert!(zoom_to(1, 2.0, 0).is_ok(), "zoom speed must be positive");
    assert!(zoom_to(0, 2.0, 0).is_err());
    assert!(
        hand_return_after(0.0, 0).is_ok(),
        "hand return time is 0 seconds or more"
    );
}

#[test]
fn an_area_needs_its_minimum_below_its_maximum() {
    // equal limits are no area ("min must be below max")
    assert!(zone_area((10.0, 10.0), (-30.0, 30.0), [0; 4]).is_err());
    assert!(zone_area((-100.0, 100.0), (5.0, 5.0), [0; 4]).is_err());
    assert!(hand_area((10.0, 10.0), (-30.0, 30.0), [0; 4]).is_err());
}

#[test]
fn a_rate_of_zero_sends_twelve_zero_bytes_whatever_mirror_and_invert_are() {
    // the vendor app releasing the joystick (capture 13, seq 525): 0x6484 with the data all
    // zero. A negated zero would put the sign bit into the frame.
    for (mirror, invert) in [(false, false), (false, true), (true, false), (true, true)] {
        let f = gimbal_rate(0.0, 0.0, mirror, invert, 525).unwrap();
        assert_eq!(f[16..28], [0u8; 12], "mirror {mirror}, invert {invert}");
    }
}
