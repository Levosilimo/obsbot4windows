#[cfg(windows)]
fn main() {
    use obsbot_device::contract::{CameraError, Ctx};
    use obsbot_device::family::link::{Link, Timing, process_sequence};
    use obsbot_device::models::tiny2lite::commands;
    use obsbot_device::models::tiny2lite::decode;
    use obsbot_device::models::tiny2lite::plan::{FRAMED, SHORT, TRACKING};
    use obsbot_windows::controls::*;
    use obsbot_windows::xu::TINY2LITE_XU_GUID;
    use std::ffi::c_void;
    use std::thread::sleep;
    use std::time::Duration;
    use windows::Win32::Media::MediaFoundation::{
        IMFActivate, IMFAttributes, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_VERSION, MFCreateAttributes,
        MFEnumDeviceSources, MFSTARTUP_FULL, MFShutdown, MFStartup,
    };
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
    use windows::core::PWSTR;

    const CONTROLS: [(&str, u32); 15] = [
        ("image.brightness", BRIGHTNESS),
        ("image.contrast", CONTRAST),
        ("image.saturation", SATURATION),
        ("image.hue", HUE),
        ("image.sharpness", SHARPNESS),
        ("exposure.compensation", EXPOSURE_COMPENSATION),
        ("exposure.gain", GAIN),
        ("image.white_balance.auto", WHITE_BALANCE_AUTO),
        ("image.white_balance.temperature", WHITE_BALANCE_TEMPERATURE),
        ("exposure.mode", EXPOSURE_MODE),
        ("exposure.time", EXPOSURE_TIME),
        ("focus.mode", FOCUS_AUTO),
        ("focus.position", FOCUS_ABSOLUTE),
        ("exposure.anti_flicker", POWER_LINE),
        ("zoom.factor", ZOOM_ABSOLUTE),
    ];

    unsafe fn text(attributes: &IMFAttributes, key: *const windows::core::GUID) -> String {
        let mut pointer = PWSTR::null();
        let mut length = 0u32;
        match unsafe { attributes.GetAllocatedString(key, &mut pointer, &mut length) } {
            Ok(()) => {
                let value = unsafe { pointer.to_string() }.unwrap_or_default();
                unsafe { CoTaskMemFree(Some(pointer.0.cast::<c_void>())) };
                value
            }
            Err(_) => String::new(),
        }
    }

    unsafe fn find_link() -> Option<String> {
        let mut attributes: Option<IMFAttributes> = None;
        unsafe { MFCreateAttributes(&mut attributes, 1) }.unwrap();
        let attributes = attributes.unwrap();
        unsafe {
            attributes
                .SetGUID(
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
                )
                .unwrap()
        };
        let mut raw: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        unsafe { MFEnumDeviceSources(&attributes, &mut raw, &mut count) }.unwrap();
        let mut found = None;
        if !raw.is_null() {
            let slice = unsafe { std::slice::from_raw_parts(raw, count as usize) };
            for activation in slice.iter().flatten() {
                let link = unsafe {
                    text(
                        activation,
                        &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
                    )
                };
                if link.to_ascii_lowercase().contains("vid_3564&pid_fef9") {
                    found = Some(link);
                }
            }
            unsafe { CoTaskMemFree(Some(raw.cast::<c_void>())) };
        }
        found
    }

    fn get(link: &mut Link, id: u32) -> Result<i32, CameraError> {
        link.ctrl_get(id, &Ctx::none())
    }

    fn rejected(link: &mut Link, id: u32, value: i32, label: &str, failures: &mut Vec<String>) {
        match link.ctrl_set(id, value, &Ctx::none()) {
            Err(CameraError::Rejected(_)) => println!("rejected {label} expected_rejected=true"),
            other => {
                println!("FAIL rejected {label} result={other:?}");
                failures.push(format!("rejected {label}"));
            }
        }
    }

    fn plain(
        link: &mut Link,
        id: u32,
        name: &str,
        initial: i32,
        target: i32,
        failures: &mut Vec<String>,
    ) {
        let set = link.ctrl_set(id, target, &Ctx::none());
        let after = get(link, id);
        let restore = link.ctrl_set(id, initial, &Ctx::none());
        let restored = get(link, id);
        println!(
            "roundtrip {name} initial={initial} set({target})={set:?} read={after:?} restore={restore:?} final={restored:?}"
        );
        if set.is_err() || after != Ok(target) || restore.is_err() || restored != Ok(initial) {
            failures.push(format!("roundtrip {name}"));
        }
    }

    fn poll_until(link: &mut Link, id: u32, target: i32, max_ms: u64) -> (Option<u64>, i32) {
        let start = std::time::Instant::now();
        loop {
            let value = get(link, id).unwrap_or(i32::MIN);
            if value == target {
                return (Some(start.elapsed().as_millis() as u64), value);
            }
            if start.elapsed().as_millis() as u64 >= max_ms {
                return (None, value);
            }
            sleep(Duration::from_millis(100));
        }
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            println!("MFStartup failed: {error}");
            return;
        }
    }
    let Some(link_text) = (unsafe { find_link() }) else {
        println!("camera not found");
        return;
    };
    let xu = match obsbot_windows::open_media_foundation(&link_text, TINY2LITE_XU_GUID) {
        Ok(xu) => xu,
        Err(error) => {
            println!("open failed: {error}");
            unsafe {
                let _ = MFShutdown();
            }
            return;
        }
    };
    let mut link = Link::new(Box::new(xu), process_sequence(), Timing::CAMERA);
    let ctx = Ctx::none();
    let mut failures = Vec::new();
    let status_before = link.read(SHORT, &ctx).expect("status before");
    let asleep_before = decode::status(&status_before)["asleep"]
        .as_bool()
        .unwrap_or(false);
    println!("asleep_before={asleep_before}");
    if asleep_before {
        let seq = link.seq();
        link.send(FRAMED, &commands::sleep(false, seq), &ctx)
            .expect("wake");
        sleep(Duration::from_secs(2));
        let status_awake = link.read(SHORT, &ctx).expect("status awake");
        println!(
            "asleep_after_wake={}",
            decode::status(&status_awake)["asleep"]
                .as_bool()
                .unwrap_or(false)
        );
    }
    sleep(Duration::from_secs(1));
    for (name, id) in CONTROLS {
        let range = link.transport().ctrl_range(id);
        println!("range {name} {range:?}");
        if !matches!(range, Ok(Some(_))) {
            failures.push(format!("range {name}"));
        }
        let value = get(&mut link, id);
        println!("initial {name} {value:?}");
        if value.is_err() {
            failures.push(format!("initial {name}"));
        }
    }
    let initial_brightness = get(&mut link, BRIGHTNESS).unwrap_or(0);
    let initial_contrast = get(&mut link, CONTRAST).unwrap_or(0);
    let initial_saturation = get(&mut link, SATURATION).unwrap_or(0);
    let initial_hue = get(&mut link, HUE).unwrap_or(0);
    let initial_sharpness = get(&mut link, SHARPNESS).unwrap_or(0);
    let initial_compensation = get(&mut link, EXPOSURE_COMPENSATION).unwrap_or(0);
    let initial_power_line = get(&mut link, POWER_LINE).unwrap_or(0);
    let initial_gain = get(&mut link, GAIN).unwrap_or(0);
    let initial_wb_auto = get(&mut link, WHITE_BALANCE_AUTO).unwrap_or(0);
    let initial_wb_temp = get(&mut link, WHITE_BALANCE_TEMPERATURE).unwrap_or(0);
    let initial_exposure_mode = get(&mut link, EXPOSURE_MODE).unwrap_or(0);
    let initial_exposure_time = get(&mut link, EXPOSURE_TIME).unwrap_or(0);
    let initial_focus_auto = get(&mut link, FOCUS_AUTO).unwrap_or(0);
    let initial_focus_pos = get(&mut link, FOCUS_ABSOLUTE).unwrap_or(0);
    let initial_zoom = get(&mut link, ZOOM_ABSOLUTE).unwrap_or(0);

    plain(
        &mut link,
        BRIGHTNESS,
        "image.brightness",
        initial_brightness,
        75,
        &mut failures,
    );
    plain(
        &mut link,
        CONTRAST,
        "image.contrast",
        initial_contrast,
        40,
        &mut failures,
    );
    plain(
        &mut link,
        SATURATION,
        "image.saturation",
        initial_saturation,
        40,
        &mut failures,
    );
    plain(&mut link, HUE, "image.hue", initial_hue, 40, &mut failures);
    plain(
        &mut link,
        SHARPNESS,
        "image.sharpness",
        initial_sharpness,
        40,
        &mut failures,
    );
    plain(
        &mut link,
        EXPOSURE_COMPENSATION,
        "exposure.compensation",
        initial_compensation,
        5,
        &mut failures,
    );
    for value in [0, 1, 2, 3] {
        let set = link.ctrl_set(POWER_LINE, value, &ctx);
        let after = get(&mut link, POWER_LINE);
        println!("roundtrip exposure.anti_flicker set({value})={set:?} read={after:?}");
        if set.is_err() || after != Ok(value) {
            failures.push(format!("exposure.anti_flicker {value}"));
        }
    }
    let restore_power = link.ctrl_set(POWER_LINE, initial_power_line, &ctx);
    println!(
        "roundtrip exposure.anti_flicker restore({initial_power_line})={restore_power:?} final={:?}",
        get(&mut link, POWER_LINE)
    );
    if restore_power.is_err() || get(&mut link, POWER_LINE) != Ok(initial_power_line) {
        failures.push("exposure.anti_flicker restore".into());
    }
    rejected(
        &mut link,
        BRIGHTNESS,
        101,
        "image.brightness 101",
        &mut failures,
    );
    let brightness_after_reject = get(&mut link, BRIGHTNESS);
    println!("after_rejected image.brightness={brightness_after_reject:?}");
    if brightness_after_reject != Ok(initial_brightness) {
        failures.push("image.brightness rejected changed value".into());
    }

    if initial_exposure_mode == 0 {
        rejected(
            &mut link,
            EXPOSURE_TIME,
            1250,
            "exposure.time auto",
            &mut failures,
        );
        rejected(&mut link, GAIN, 10, "exposure.gain auto", &mut failures);
    } else {
        let to_auto = link.ctrl_set(EXPOSURE_MODE, 0, &ctx);
        println!(
            "exposure.mode auto set={to_auto:?} read={:?}",
            get(&mut link, EXPOSURE_MODE)
        );
        if to_auto.is_err() || get(&mut link, EXPOSURE_MODE) != Ok(0) {
            failures.push("exposure.mode auto".into());
        }
        rejected(
            &mut link,
            EXPOSURE_TIME,
            1250,
            "exposure.time auto",
            &mut failures,
        );
        rejected(&mut link, GAIN, 10, "exposure.gain auto", &mut failures);
    }
    let to_manual = link.ctrl_set(EXPOSURE_MODE, 1, &ctx);
    println!(
        "exposure.mode manual set={to_manual:?} read={:?}",
        get(&mut link, EXPOSURE_MODE)
    );
    if to_manual.is_err() || get(&mut link, EXPOSURE_MODE) != Ok(1) {
        failures.push("exposure.mode manual".into());
    }
    for value in [1250, 625, 2500, 1] {
        let set = link.ctrl_set(EXPOSURE_TIME, value, &ctx);
        let after = get(&mut link, EXPOSURE_TIME);
        println!("roundtrip exposure.time set({value})={set:?} read={after:?}");
        if set.is_err() || after != Ok(value) {
            failures.push(format!("exposure.time {value}"));
        }
    }
    let clamped = link.ctrl_set(EXPOSURE_TIME, 3000, &ctx);
    let clamped_read = get(&mut link, EXPOSURE_TIME);
    println!("clamp exposure.time set(3000)={clamped:?} read={clamped_read:?}");
    if clamped.is_err() || clamped_read != Ok(2500) {
        failures.push("exposure.time clamp".into());
    }
    rejected(
        &mut link,
        EXPOSURE_TIME,
        0,
        "exposure.time 0",
        &mut failures,
    );
    let restore_time = link.ctrl_set(EXPOSURE_TIME, initial_exposure_time, &ctx);
    println!(
        "roundtrip exposure.time restore({initial_exposure_time})={restore_time:?} final={:?}",
        get(&mut link, EXPOSURE_TIME)
    );
    if restore_time.is_err() || get(&mut link, EXPOSURE_TIME) != Ok(initial_exposure_time) {
        failures.push("exposure.time restore".into());
    }
    let gain_set = link.ctrl_set(GAIN, 10, &ctx);
    let gain_after = get(&mut link, GAIN);
    let gain_restore = link.ctrl_set(GAIN, initial_gain, &ctx);
    let gain_final = get(&mut link, GAIN);
    println!(
        "roundtrip exposure.gain initial={initial_gain} set(10)={gain_set:?} read={gain_after:?} restore={gain_restore:?} final={gain_final:?}"
    );
    if gain_set.is_err()
        || gain_after != Ok(10)
        || gain_restore.is_err()
        || gain_final != Ok(initial_gain)
    {
        failures.push("exposure.gain".into());
    }
    rejected(
        &mut link,
        EXPOSURE_MODE,
        2,
        "exposure.mode 2",
        &mut failures,
    );
    let exposure_restore = link.ctrl_set(EXPOSURE_MODE, initial_exposure_mode, &ctx);
    let exposure_final = get(&mut link, EXPOSURE_MODE);
    println!(
        "roundtrip exposure.mode restore({initial_exposure_mode})={exposure_restore:?} final={exposure_final:?}"
    );
    if exposure_restore.is_err() || exposure_final != Ok(initial_exposure_mode) {
        failures.push("exposure.mode restore".into());
    }

    if initial_wb_auto == 1 {
        rejected(
            &mut link,
            WHITE_BALANCE_TEMPERATURE,
            5000,
            "image.white_balance.temperature auto",
            &mut failures,
        );
    }
    let wb_manual = link.ctrl_set(WHITE_BALANCE_AUTO, 0, &ctx);
    println!(
        "white_balance.auto manual set={wb_manual:?} read={:?}",
        get(&mut link, WHITE_BALANCE_AUTO)
    );
    if wb_manual.is_err() || get(&mut link, WHITE_BALANCE_AUTO) != Ok(0) {
        failures.push("white_balance.auto manual".into());
    }
    plain(
        &mut link,
        WHITE_BALANCE_TEMPERATURE,
        "image.white_balance.temperature",
        initial_wb_temp,
        3800,
        &mut failures,
    );
    rejected(
        &mut link,
        WHITE_BALANCE_AUTO,
        2,
        "white_balance.auto 2",
        &mut failures,
    );
    let wb_auto = link.ctrl_set(WHITE_BALANCE_AUTO, 1, &ctx);
    let wb_auto_read = get(&mut link, WHITE_BALANCE_AUTO);
    let wb_temp_auto = get(&mut link, WHITE_BALANCE_TEMPERATURE);
    println!("white_balance.auto auto set={wb_auto:?} read={wb_auto_read:?} temp={wb_temp_auto:?}");
    if wb_auto.is_err() || wb_auto_read != Ok(1) {
        failures.push("white_balance.auto auto".into());
    }
    rejected(
        &mut link,
        WHITE_BALANCE_TEMPERATURE,
        5000,
        "image.white_balance.temperature auto after manual",
        &mut failures,
    );
    if initial_wb_auto == 0 {
        let _ = link.ctrl_set(WHITE_BALANCE_AUTO, 0, &ctx);
    }
    let wb_final = get(&mut link, WHITE_BALANCE_AUTO);
    let wb_temp_final = get(&mut link, WHITE_BALANCE_TEMPERATURE);
    println!("white_balance.auto final={wb_final:?} temp={wb_temp_final:?}");
    if wb_final != Ok(initial_wb_auto) {
        failures.push("white_balance.auto restore".into());
    }

    if initial_focus_auto == 1 {
        rejected(
            &mut link,
            FOCUS_ABSOLUTE,
            20,
            "focus.position auto",
            &mut failures,
        );
    }
    let focus_manual = link.ctrl_set(FOCUS_AUTO, 0, &ctx);
    println!(
        "focus.mode manual set={focus_manual:?} read={:?}",
        get(&mut link, FOCUS_AUTO)
    );
    if focus_manual.is_err() || get(&mut link, FOCUS_AUTO) != Ok(0) {
        failures.push("focus.mode manual".into());
    }
    plain(
        &mut link,
        FOCUS_ABSOLUTE,
        "focus.position",
        initial_focus_pos,
        20,
        &mut failures,
    );
    rejected(
        &mut link,
        FOCUS_ABSOLUTE,
        101,
        "focus.position 101",
        &mut failures,
    );
    rejected(&mut link, FOCUS_AUTO, 2, "focus.mode 2", &mut failures);
    let focus_auto = link.ctrl_set(FOCUS_AUTO, 1, &ctx);
    let focus_auto_read = get(&mut link, FOCUS_AUTO);
    let focus_pos_auto = get(&mut link, FOCUS_ABSOLUTE);
    println!("focus.mode auto set={focus_auto:?} read={focus_auto_read:?} pos={focus_pos_auto:?}");
    if focus_auto.is_err() || focus_auto_read != Ok(1) {
        failures.push("focus.mode auto".into());
    }
    rejected(
        &mut link,
        FOCUS_ABSOLUTE,
        20,
        "focus.position auto after manual",
        &mut failures,
    );
    if initial_focus_auto == 0 {
        let _ = link.ctrl_set(FOCUS_AUTO, 0, &ctx);
    }
    let focus_final = get(&mut link, FOCUS_AUTO);
    let focus_pos_final = get(&mut link, FOCUS_ABSOLUTE);
    println!("focus.mode final={focus_final:?} pos={focus_pos_final:?}");
    if focus_final != Ok(initial_focus_auto) {
        failures.push("focus.mode restore".into());
    }

    let zoom_target = if initial_zoom == 50 { 25 } else { 50 };
    let zoom_set = link.ctrl_set(ZOOM_ABSOLUTE, zoom_target, &ctx);
    let (zoom_ms, zoom_after) = poll_until(&mut link, ZOOM_ABSOLUTE, zoom_target, 5000);
    let zoom_query = link
        .query(FRAMED, TRACKING, 0x6804, &ctx)
        .ok()
        .and_then(|block| decode::zoom(&block));
    println!(
        "roundtrip zoom.factor initial={initial_zoom} set({zoom_target})={zoom_set:?} read={zoom_after} settled_ms={zoom_ms:?} query={zoom_query:?}"
    );
    if zoom_set.is_err() || zoom_ms.is_none() {
        failures.push("zoom.factor set".into());
    }
    let zoom_restore = link.ctrl_set(ZOOM_ABSOLUTE, initial_zoom, &ctx);
    let (zoom_restore_ms, zoom_final) = poll_until(&mut link, ZOOM_ABSOLUTE, initial_zoom, 5000);
    println!(
        "roundtrip zoom.factor restore({initial_zoom})={zoom_restore:?} read={zoom_final} settled_ms={zoom_restore_ms:?}"
    );
    if zoom_restore.is_err() || zoom_restore_ms.is_none() {
        failures.push("zoom.factor restore".into());
    }

    let unknown_range = link.transport().ctrl_range(0x0001_0001);
    println!("unknown_range={unknown_range:?}");
    if unknown_range != Ok(None) {
        failures.push("unknown range".into());
    }

    if asleep_before {
        let seq = link.seq();
        let sent = link.send(FRAMED, &commands::sleep(true, seq), &ctx);
        println!("sleep sent={sent:?}");
        let start = std::time::Instant::now();
        loop {
            let status = link.read(SHORT, &ctx).ok();
            let asleep = status
                .as_ref()
                .and_then(|block| decode::status(block)["asleep"].as_bool())
                .unwrap_or(false);
            if asleep || start.elapsed() >= Duration::from_secs(8) {
                println!("asleep_after_restore={asleep}");
                if !asleep {
                    failures.push("sleep restore".into());
                }
                break;
            }
            sleep(Duration::from_millis(500));
        }
    }
    println!("failures={failures:?}");
    unsafe {
        let _ = MFShutdown();
    }
    if !failures.is_empty() {
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    println!("the controls probe runs on Windows only");
}
