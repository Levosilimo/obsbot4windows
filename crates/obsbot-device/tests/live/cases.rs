use super::*;

#[test]
#[ignore = "needs a Tiny 2 Lite and OBSBOT_LIVE=1"]
fn live_cam_25_the_sysfs_facts() {
    let Some((found, _)) = camera(false) else {
        return;
    };
    println!("{}", serde_json::to_string_pretty(&found.usb).unwrap());
    println!("devnum {} video node {:?}", found.devnum, found.video_node);
    assert_eq!(
        (found.usb.vendor.as_str(), found.usb.product.as_str()),
        ("3564", "fef9")
    );
    assert!(found.video_node.is_some(), "a node with index 0");
    assert!(
        found
            .usb
            .extension_units
            .iter()
            .any(|u| u.guid == plan::XU_GUID),
        "the extension unit of the registry entry"
    );
}

#[test]
#[ignore = "needs a Tiny 2 Lite and OBSBOT_LIVE=1"]
fn live_cam_1_the_identity_queries_answer() {
    let Some((_, mut cam)) = camera(false) else {
        return;
    };
    let start = Instant::now();
    let id = cam
        .identity(
            Need {
                serial: true,
                firmware: true,
            },
            &Ctx::none(),
        )
        .unwrap();
    println!("identity attempt took {:?}", start.elapsed());
    let serial = id.serial.expect("a serial answer");
    println!("serial {} firmware {:?}", short_id(&serial), id.firmware);
    assert!(is_valid_serial(&serial), "the serial format of 5.5");
    assert_eq!(serial.len(), 14, "14 ASCII characters (8.8)");
}

#[test]
#[ignore = "needs a Tiny 2 Lite and OBSBOT_LIVE=1"]
fn live_cam_10_cam_20_a_cold_read_of_every_group() {
    let Some((found, mut cam)) = camera(false) else {
        return;
    };
    // CAM-20: the first byte of the status block (0 while the camera boots?)
    let block = link(&found).read(6, &Ctx::none()).unwrap();
    println!("status block byte 0: {:#04x}", block[0]);
    let mut total = Duration::ZERO;
    for g in cam.poll_plan().to_vec() {
        let start = Instant::now();
        let r = cam.read(&g.name, &Ctx::none());
        let took = start.elapsed();
        total += took;
        match r {
            Ok(v) => println!("{:<12} {:>6} ms  {}", g.name, took.as_millis(), json!(v)),
            Err(e) => println!("{:<12} {:>6} ms  FAILED: {e}", g.name, took.as_millis()),
        }
    }
    println!(
        "a cold read of every group: {} ms (CAM-10)",
        total.as_millis()
    );
}

#[test]
#[ignore = "needs a Tiny 2 Lite and OBSBOT_LIVE=1"]
fn live_the_uvc_ranges_the_description_holds() {
    // the bounds, steps and defaults of the description are backed by the recorded range answers
    // (captures 01, 14, 16, 18; tests/evidence.rs); here the unit reports its own (a read). A
    // mismatch is fixed by a contract-change PR of the description.
    let Some((found, cam)) = camera(false) else {
        return;
    };
    let desc = cam.description().clone();
    let mut link = link(&found);
    let mut mismatches = Vec::new();
    for (leaf, id) in decode::UVC {
        let range = link.transport().ctrl_range(id).unwrap();
        let s = &desc.settings[leaf];
        println!("{leaf:<34} camera {range:?}");
        let Some(r) = range else {
            mismatches.push(format!("{leaf}: the camera has no control {id:#010x}"));
            continue;
        };
        // exposure.time is in 100 µs units on the camera, µs in the description
        let scale = if leaf == "exposure.time" { 100.0 } else { 1.0 };
        for (key, camera) in [
            ("min", r.min),
            ("max", r.max),
            ("step", r.step),
            ("default", r.default),
        ] {
            if let Some(ours) = number(s, key)
                && (ours - f64::from(camera) * scale).abs() > 1e-9
            {
                mismatches.push(format!(
                    "{leaf}#{key}: description {ours}, camera {}",
                    f64::from(camera) * scale
                ));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

/// Writes `value` to `leaf`, then reads the leaf's group once a second for up to 10 s until it
/// shows `value`; puts the value read before back. Returns the lag, or the last value read (or
/// why the write failed).
fn write_and_watch(cam: &mut dyn Camera, leaf: &str, value: &Value) -> Result<Duration, Value> {
    let before = read_leaf(cam, leaf).unwrap();
    if let Err(e) = cam.apply(leaf, value, &Ctx::none()) {
        return Err(json!(format!("not written: {e}")));
    }
    let start = Instant::now();
    let outcome = loop {
        let last = read_leaf(cam, leaf).unwrap();
        if values::same(&last, value) {
            break Ok(start.elapsed());
        }
        if start.elapsed() > Duration::from_secs(10) {
            break Err(last);
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    restore(cam, leaf, &before);
    outcome
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_23_the_u_rows_that_read_back() {
    // U-4 (offset bounds), U-6 (hand return time); each written, read back, restored. The
    // lags are CAM-5 data, the start-mode rows included: `normal` and `unset` are backed by
    // capture 08 and check no U-row. U-5 (hand axes) left the description (PX-U-5), the other
    // start modes left it too (PX-U-18). A leaf whose value cannot be written back is skipped.
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, false);
    let cam = guard.cam();
    let rows: &[(&str, Value)] = &[
        ("framing.offset.x", json!(-0.16)),
        ("framing.offset.x", json!(0.16)),
        ("framing.offset.y", json!(-0.16)),
        ("framing.offset.y", json!(0.16)),
        ("hand.return_after", json!(3.0)),
        ("power_on.start.mode", json!("normal")),
        ("power_on.start.mode", json!("unset")),
    ];
    let mut failed = Vec::new();
    for (leaf, value) in rows {
        if let Some(why) = read_leaf(cam, leaf)
            .ok()
            .and_then(|before| not_restorable(cam, leaf, &before))
        {
            println!("skip {leaf} = {value}: {why}");
            continue;
        }
        match write_and_watch(cam, leaf, value) {
            Ok(lag) => println!("pass {leaf} = {value} after {} ms", lag.as_millis()),
            Err(last) => {
                println!(
                    "FAIL {leaf} = {value}: reads {last}; asleep {}",
                    asleep_text(cam)
                );
                failed.push(format!("{leaf} = {value}"));
            }
        }
    }
    assert!(
        failed.is_empty(),
        "rows that failed (their U-row becomes PX-U-n): {failed:?}"
    );
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_16_an_area_wholly_beyond_the_stored_one() {
    // U-8: the bounds go min then max; a new range wholly above or below the stored one
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, false);
    let cam = guard.cam();
    let mut failed = Vec::new();
    for leaf in [
        "zone.area.pan",
        "zone.area.tilt",
        "hand.area.pan",
        "hand.area.tilt",
    ] {
        let before = read_leaf(cam, leaf).unwrap();
        for (lo, hi) in [(-20.0, 20.0), (40.0, 60.0), (-60.0, -40.0)] {
            let v = json!({"min": lo, "max": hi});
            match write_and_watch(cam, leaf, &v) {
                Ok(_) => println!("pass {leaf} = {v}"),
                Err(last) => {
                    println!(
                        "FAIL {leaf} = {v}: reads {last}; asleep {}",
                        asleep_text(cam)
                    );
                    failed.push(format!("{leaf} = {v}"));
                }
            }
        }
        restore(cam, leaf, &before);
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_5_every_writable_leaf_reads_back_and_its_lag() {
    // CAM-5: each writable leaf with a readback written to a value next to its own (its
    // `requires` met first), read back once a second, put back; the lags are `settle_ms` data.
    // After each leaf, a leaf that its write moved as well is named and put back, so that every
    // leaf starts from the state the test found (CS-1: the field of view had moved to medium
    // before its own turn, and was then put back to medium).
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, false);
    let start = guard.start.clone();
    let cam = guard.cam();
    let desc = cam.description().clone();
    let mut failed = Vec::new();
    for leaf in swept(cam) {
        wake_up(cam, &leaf);
        let s = &desc.settings[&leaf];
        let met = meet(cam, s);
        let before = read_leaf(cam, &leaf);
        let why_not = before
            .as_ref()
            .ok()
            .and_then(|b| not_restorable(cam, &leaf, b));
        let value = match why_not {
            Some(_) => None,
            None => before.as_ref().ok().and_then(|b| other_value(s, b)),
        };
        match value {
            None => println!(
                "skip {leaf}: {}",
                why_not.unwrap_or_else(|| format!("it reads {before:?}"))
            ),
            Some(value) => match write_and_watch(cam, &leaf, &value) {
                Ok(lag) => println!("pass {leaf} = {value} after {} ms", lag.as_millis()),
                Err(last) => {
                    println!(
                        "FAIL {leaf} = {value}: reads {last}; asleep {}",
                        asleep_text(cam)
                    );
                    failed.push(format!("{leaf} = {value}"));
                }
            },
        }
        for (path, v) in met.iter().rev() {
            restore(cam, path, v);
        }
        for (other, now) in put_back(cam, &start) {
            println!(
                "after {leaf}: {other} reads {now}, {} at the start: put back",
                start[&other]
            );
        }
    }
    assert!(
        failed.is_empty(),
        "leaves that did not read back within 10 s: {failed:?}"
    );
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_2_cam_3_cam_22_asleep() {
    // CAM-2: which groups read and which writes and actions the camera takes while asleep,
    // and whether it keeps them after the wake; CAM-3: `zoom.factor` asleep, and the time from
    // `wake` until the status reports awake; CAM-22: the live pose asleep, the go-return
    // actions and the pose-taking actions (a save into a free preset slot, a new view, both
    // deleted again). Everything written is put back.
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, true);
    let cam = guard.cam();
    let desc = cam.description().clone();
    let awake = state(cam);
    assert_eq!(awake.at("asleep"), Some(&json!(false)), "start awake");
    act(cam, "sleep", json!({}), &awake).unwrap();
    let slept = until_asleep_is(cam, true).expect("asleep within 20 s");
    println!("asleep {} ms after `sleep`", slept.as_millis());

    for g in cam.poll_plan().to_vec() {
        match cam.read(&g.name, &Ctx::none()) {
            Ok(v) => println!("asleep read {:<12} {}", g.name, json!(v)),
            Err(e) => println!("asleep read {:<12} FAILED: {e}", g.name),
        }
    }
    let mut written = Vec::new();
    for leaf in swept(cam) {
        let Some(before) = awake.at(&leaf).cloned() else {
            continue;
        };
        let Some(value) = other_value(&desc.settings[&leaf], &before) else {
            continue;
        };
        match cam.apply(&leaf, &value, &Ctx::none()) {
            Ok(()) => {
                println!("asleep write {leaf} = {value}: sent");
                written.push((leaf, before, value));
            }
            Err(e) => println!("asleep write {leaf} = {value}: {e}"),
        }
    }
    let slot = free_preset_slot(&desc, &awake);
    let mut actions = vec![
        ("gimbal.move", json!({"pan": 10, "tilt": 5})),
        ("zoom.move", json!({"speed": "fast", "factor": 2})),
        ("zone.go_return", json!({})),
        ("hand.go_return", json!({})),
    ];
    if let Some(slot) = slot {
        actions.push(("preset.save", json!({ "slot": slot })));
    }
    for (action, p) in &actions {
        println!(
            "asleep do {action} {p}: {:?}",
            act(cam, action, p.clone(), &awake)
        );
    }
    let view = act(cam, "view.save", json!({"name": "cam22"}), &awake);
    println!("asleep do view.save: {view:?}");

    act(cam, "wake", json!({}), &awake).unwrap();
    let woke = until_asleep_is(cam, false).expect("awake within 20 s");
    println!("awake {} ms after `wake` (CAM-3)", woke.as_millis());
    for (leaf, _, value) in &written {
        let now = read_leaf(cam, leaf);
        let kept = now.as_ref().is_ok_and(|v| values::same(v, value));
        println!(
            "after the wake {leaf}: wrote {value}, reads {now:?}: {}",
            if kept { "kept" } else { "not kept" }
        );
    }
    let after = state(cam);
    println!(
        "after the wake: pan {:?} tilt {:?} zoom {:?}",
        after.at("gimbal.pan"),
        after.at("gimbal.tilt"),
        after.at("zoom.factor")
    );

    // put back: the saved preset and view, the writes, the pose
    if let Some(slot) = slot
        && let Some(p) = preset(&after, slot)
    {
        println!("the preset saved asleep is there: {p}");
        act(cam, "preset.delete", json!({ "slot": slot }), &after).unwrap();
    }
    if let Ok(Some(result)) = &view {
        let id = result["id"].clone();
        println!(
            "view.save asleep gave id {id}; views now {:?}",
            after.at("views")
        );
        if let Err(e) = act(cam, "view.delete", json!({ "id": id }), &after) {
            eprintln!("WARNING: view {id} not deleted: {e}");
        }
    }
    for (leaf, before, _) in written.iter().rev() {
        restore(cam, leaf, before);
    }
    if let (Some(pan), Some(tilt)) = (awake.at("gimbal.pan"), awake.at("gimbal.tilt")) {
        let back = json!({"pan": pan, "tilt": tilt});
        if let Err(e) = act(cam, "gimbal.move", back, &awake) {
            eprintln!("WARNING: the gimbal not moved back: {e}");
        }
    }
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_4_the_zoom_readback_during_a_slow_zoom_move() {
    // CAM-4: during a speed-limited `zoom.move`, does the zoom readback show the target or the
    // factor on the way? The readings every 200 ms are the answer. The zoom is put back.
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, false);
    let cam = guard.cam();
    let before = read_leaf(cam, "zoom.factor").unwrap();
    let target = if before.as_f64().unwrap_or(1.0) < 2.5 {
        4.0
    } else {
        1.0
    };
    let st = State::new(true);
    act(
        cam,
        "zoom.move",
        json!({"speed": "slow", "factor": target}),
        &st,
    )
    .unwrap();
    let start = Instant::now();
    let mut readings = Vec::new();
    while start.elapsed() < Duration::from_secs(6) {
        let v = read_leaf(cam, "zoom.factor");
        println!("{:>5} ms  zoom.factor {v:?}", start.elapsed().as_millis());
        readings.push(v);
        std::thread::sleep(Duration::from_millis(200));
    }
    if let Err(e) = act(
        cam,
        "zoom.move",
        json!({"speed": "fast", "factor": before}),
        &st,
    ) {
        eprintln!("WARNING: the zoom not put back: {e}");
    }
    let first = readings.first().and_then(|r| r.as_ref().ok());
    let shows_target = first.is_some_and(|v| values::same(v, &json!(target)));
    println!(
        "the first reading {first:?} shows {}",
        if shows_target {
            "the target"
        } else {
            "the factor on the way"
        }
    );
    assert!(
        readings.iter().all(Result::is_ok),
        "every zoom read answered"
    );
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_5_the_zoom_factor_lag_at_100_ms() {
    // CAM-5 for `zoom.factor` (CS-2, 2026-11-26): the check script saw 4 only at the daemon's
    // settle read (3106 and 3104 ms), which runs when `settle_ms` has passed and so gives no
    // lag (spec 9.4). Here the zoom is read every 100 ms after each write, across the whole
    // range both ways, three times; the largest lag must stay within `settle_ms`. The zoom
    // is put back. (Measured 2026-11-26: 2527 to 2560 ms. A write of 2.5 read back as 2.51,
    // so the values are the bounds, as the check script writes them.)
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, false);
    let cam = guard.cam();
    if wake_up(cam, "zoom.factor") {
        // a zoom write right after a wake was not taken (CAM-36; again 2026-11-26)
        std::thread::sleep(Duration::from_secs(3));
    }
    let before = read_leaf(cam, "zoom.factor").unwrap();
    let mut worst = Duration::ZERO;
    let mut failed = Vec::new();
    for round in 1..=3 {
        for value in [json!(1), json!(4), json!(1)] {
            if let Err(e) = cam.apply("zoom.factor", &value, &Ctx::none()) {
                failed.push(format!("round {round}: {value} not written: {e}"));
                continue;
            }
            let start = Instant::now();
            let lag = loop {
                let now = read_leaf(cam, "zoom.factor");
                if now.as_ref().is_ok_and(|v| values::same(v, &value)) {
                    break Some(start.elapsed());
                }
                if start.elapsed() > Duration::from_secs(10) {
                    println!("round {round}: {value} not read within 10 s: {now:?}");
                    break None;
                }
                std::thread::sleep(Duration::from_millis(100));
            };
            match lag {
                Some(lag) => {
                    println!(
                        "round {round}: zoom.factor = {value} after {} ms",
                        lag.as_millis()
                    );
                    worst = worst.max(lag);
                }
                None => failed.push(format!("round {round}: {value}")),
            }
        }
    }
    restore(cam, "zoom.factor", &before);
    println!(
        "largest lag {} ms, settle_ms {SETTLE_MS}",
        worst.as_millis()
    );
    assert!(failed.is_empty(), "{failed:?}");
    assert!(
        worst <= Duration::from_millis(u64::from(SETTLE_MS)),
        "zoom.factor lags {} ms, more than settle_ms {SETTLE_MS}",
        worst.as_millis()
    );
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_13_anti_flicker_and_exposure_mode_in_both_orders() {
    // CAM-13: `exposure.anti_flicker` and `exposure.mode` written one right after the other, in
    // both orders. CS-1 (2026-11-25): `exposure.mode=manual` and then `anti_flicker=off` loses
    // the anti-flicker write, the other order keeps both; so the model's apply order puts
    // `exposure.anti_flicker` first (8.8). Both orders are printed; the model's must keep both.
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, false);
    let cam = guard.cam();
    let desc = cam.description().clone();
    let leaves = ["exposure.anti_flicker", "exposure.mode"];
    let before: Vec<Value> = leaves.iter().map(|l| read_leaf(cam, l).unwrap()).collect();
    let wanted: Vec<Value> = leaves
        .iter()
        .zip(&before)
        .map(|(l, b)| other_value(&desc.settings[*l], b).unwrap())
        .collect();
    let model_order = cam.order(&leaves);
    let mut failed = Vec::new();
    for order in [[0, 1], [1, 0]] {
        for i in order {
            cam.apply(leaves[i], &wanted[i], &Ctx::none()).unwrap();
        }
        std::thread::sleep(Duration::from_secs(3));
        let name = format!("{} then {}", leaves[order[0]], leaves[order[1]]);
        for (leaf, value) in leaves.iter().zip(&wanted) {
            let now = read_leaf(cam, leaf).unwrap();
            let ok = values::same(&now, value);
            println!(
                "{name}: {leaf} wrote {value}, reads {now}: {}",
                if ok { "pass" } else { "FAIL" }
            );
            if !ok && model_order == [leaves[order[0]], leaves[order[1]]] {
                failed.push(format!("{name}: {leaf}"));
            }
        }
        for (leaf, value) in leaves.iter().zip(&before).rev() {
            restore(cam, leaf, value);
        }
        std::thread::sleep(Duration::from_secs(3));
    }
    assert!(
        failed.is_empty(),
        "the model's apply order {model_order:?} loses a write (8.8): {failed:?}"
    );
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_15_a_manual_value_while_its_automatic_control_is_on() {
    // CAM-15: the white-balance temperature and the absolute focus written while their
    // automatic control is on (the model sends what it is given; the daemon's `requires` check
    // refuses it before). The outcome printed is the answer; both are put back.
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, false);
    let cam = guard.cam();
    let desc = cam.description().clone();
    for (auto, on, leaf) in [
        (
            "image.white_balance.auto",
            json!(true),
            "image.white_balance.temperature",
        ),
        ("focus.mode", json!("continuous"), "focus.position"),
    ] {
        let auto_before = read_leaf(cam, auto).unwrap();
        let before = match read_leaf(cam, leaf) {
            Ok(v) => v,
            // the temperature is not read while the automatic white balance is on (#386): read
            // it with the automatic control off, which the end of the loop puts back
            Err(CameraError::NoAnswer(_)) => {
                cam.apply(auto, &json!(false), &Ctx::none()).unwrap();
                read_leaf(cam, auto).unwrap();
                read_leaf(cam, leaf).unwrap()
            }
            Err(e) => panic!("{leaf}: {e}"),
        };
        cam.apply(auto, &on, &Ctx::none()).unwrap();
        let value = other_value(&desc.settings[leaf], &before).unwrap();
        let sent = cam.apply(leaf, &value, &Ctx::none());
        std::thread::sleep(Duration::from_secs(2));
        println!(
            "{auto} = {on}, then {leaf} = {value}: {sent:?}; it reads {:?}",
            read_leaf(cam, leaf)
        );
        meet(cam, &desc.settings[leaf]);
        restore(cam, leaf, &before);
        restore(cam, auto, &auto_before);
    }
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_17_gimbal_moves_with_speed() {
    // CAM-17 (U-9): `gimbal.move` with a speed near the tilt limit, at the speed ceiling, and
    // with one axis only; each must arrive within 1°. CS-1 (2026-11-25) sent the tilt limit and
    // the speed ceiling in one move, which did not move at all, so which of the two the camera
    // refuses stayed open: they are separate moves here. The guard puts the pose back, also
    // when a move fails or panics.
    let Some((_, cam)) = camera(true) else {
        return;
    };
    let mut guard = Guard::new(cam, true);
    let cam = guard.cam();
    let desc = cam.description().clone();
    let p = &desc.actions["gimbal.move"].params;
    // with a speed, the model refuses a tilt above SPEED_TILT_MAX (U-9)
    let tilt_max = act::SPEED_TILT_MAX;
    let speed_max = number(&p["speed"], "max").unwrap();
    let st = State::new(true);
    let mut failed = Vec::new();
    for (params, want) in [
        (
            json!({"pan": 0, "tilt": tilt_max, "speed": speed_max / 2.0}),
            (Some(0.0), Some(tilt_max)),
        ),
        (
            json!({"pan": 0, "tilt": 0, "speed": speed_max}),
            (Some(0.0), Some(0.0)),
        ),
        (
            json!({"pan": 30, "speed": speed_max / 2.0}),
            (Some(30.0), None),
        ),
        (
            json!({"tilt": -10, "speed": speed_max / 2.0}),
            (None, Some(-10.0)),
        ),
    ] {
        wake_up(cam, &format!("gimbal.move {params}"));
        let sent = act(cam, "gimbal.move", params.clone(), &st);
        std::thread::sleep(Duration::from_secs(4));
        let now = read_pose(cam);
        let near = |got: f64, want: Option<f64>| want.is_none_or(|w| (got - w).abs() <= 1.0);
        let ok =
            sent.is_ok() && now.is_some_and(|(pan, tilt)| near(pan, want.0) && near(tilt, want.1));
        println!(
            "gimbal.move {params}: {sent:?}, pose {now:?}: {}; asleep {}",
            if ok { "pass" } else { "FAIL" },
            asleep_text(cam)
        );
        if !ok {
            failed.push(params.to_string());
        }
    }
    assert!(
        failed.is_empty(),
        "moves that did not arrive (U-9): {failed:?}"
    );
}

#[test]
#[ignore = "writes to a Tiny 2 Lite: OBSBOT_LIVE=1 and OBSBOT_LIVE_WRITE=1"]
fn live_cam_35_a_preset_saved_without_a_name() {
    // CAM-35: what the camera reports as the name of a preset saved without one (obsbot4linux
    // sends none). The preset goes into a free slot and is deleted again; with no free slot
    // the test writes nothing.
    let Some((_, mut cam)) = camera(true) else {
        return;
    };
    let cam = cam.as_mut();
    let desc = cam.description().clone();
    let st = state(cam);
    let Some(slot) = free_preset_slot(&desc, &st) else {
        eprintln!("skipped: no free preset slot, or the presets did not read");
        return;
    };
    act(cam, "preset.save", json!({ "slot": slot }), &st).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let st = state(cam);
    let saved = preset(&st, slot).cloned();
    println!("preset {slot}, saved without a name, reads {saved:?}");
    if let Err(e) = act(cam, "preset.delete", json!({ "slot": slot }), &st) {
        eprintln!("WARNING: preset {slot} not deleted: {e}");
    }
    let saved = saved.expect("the saved preset is listed");
    assert!(
        saved.get("name").is_some(),
        "the item has its name field: a string, or null"
    );
}
