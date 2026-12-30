// SPDX-License-Identifier: GPL-3.0-or-later

//! The description of the Tiny 2 Lite as data (design spec 4.3, 4.4, 8.8; field ledger
//! `docs/field-ledger.md`). `descriptions/tiny2lite.json` is generated from it.
//!
//! The fields, values and bounds of spec section 9.3 were 0.13.2 functions without backing;
//! [`UNBACKED`] marked each with its row. Camera session CS-1 kept or removed every one of
//! them, so the list is empty: a new mark would fail the evidence test of a tested model.

use obsbot_proto::{Action, Asleep, Description, Setting, SettingType, Unit, Warning};
use serde_json::json;

/// The tracking modes of `tracking.mode` and `power_on.mode`.
pub const MODES: [&str; 10] = [
    "static",
    "normal",
    "upper_body",
    "close_up",
    "headless",
    "lower_body",
    "desk",
    "whiteboard",
    "hand",
    "group",
];

/// The one model-wide settle bound (8.8): 3000 ms for every writable leaf with a readback.
pub const SETTLE_MS: u32 = 3000;

/// Every mark of spec 9.3: (key, row). Keys: `<path>` a field; `<path>=<value>` an enum
/// value; `<path>@min` or `@max` a bound; `<path>#<aspect>` a property that is not a value or
/// a bound; `do:<action>`, `do:<action>.<param>=<value>`, `do:<action>.<param>@max` and
/// `do:<action>#<aspect>` the same for actions.
pub const UNBACKED: &[(&str, &str)] = &[];

/// Bounds, steps and defaults that this description holds without backing (the W0 plan's
/// decision 12): `<path>@min`, `<path>@max`, `<path>#step`, `<path>#default`. None today: the
/// camera's UVC range answers recorded in captures 01, 14, 16 and 18 back every one of them
/// (`levels.rs`, `tests/evidence.rs`).
pub const UNCONFIRMED: &[&str] = &[];

/// A writable leaf with a readback: asleep `unknown` until CAM-2, the model-wide settle bound.
fn w(s: Setting) -> Setting {
    s.asleep(Asleep::Unknown).settle_ms(SETTLE_MS)
}

/// A writable leaf the camera cannot report (`readback: false`, 8.8).
fn w_no_readback(s: Setting) -> Setting {
    s.asleep(Asleep::Unknown).no_readback()
}

/// A pose `{pan, tilt, zoom}` in degrees and zoom factor, within the gimbal range.
pub fn pose(label: &str) -> Setting {
    Setting::composite(
        SettingType::Pose,
        label,
        &[("pan", -150.0), ("tilt", -70.0), ("zoom", 1.0)],
        &[("pan", 150.0), ("tilt", 90.0), ("zoom", 4.0)],
    )
    .units(&[
        ("pan", Unit::Deg),
        ("tilt", Unit::Deg),
        ("zoom", Unit::Factor),
    ])
    .precisions(&[("pan", 0.1), ("tilt", 0.1), ("zoom", 0.01)])
}

fn angle_range(label: &str, lo: f64, hi: f64) -> Setting {
    w(Setting::range(label, lo, hi).unit(Unit::Deg).precision(0.1))
}

fn uvc(label: &str, min: f64, max: f64, default: f64) -> Setting {
    w(Setting::number(label, min, max)
        .step(1.0)
        .precision(1.0)
        .default_value(json!(default)))
}

/// A start picture value 0..100 of the initial-state block (#89); `null` not set.
fn start_image(label: &str) -> Setting {
    w(Setting::number(label, 0.0, 100.0)
        .step(1.0)
        .precision(1.0)
        .writable_null())
}

fn slot() -> Setting {
    Setting::number("Preset slot", 0.0, 2.0).step(1.0)
}

fn view_id() -> Setting {
    Setting::new(SettingType::Number, "View id")
        .min(0.0)
        .step(1.0)
}

fn name() -> Setting {
    Setting::string("Name", 32, true)
}

/// The tracking mode a preset applies when it is recalled (#105): the modes of
/// [`super::presets::PRESET_MODES`], with `keep` only where `with_keep`. The camera cannot report
/// it, so the label says so.
fn preset_mode(with_keep: bool) -> Setting {
    let modes: Vec<&str> = super::presets::PRESET_MODES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| with_keep || *name != "keep")
        .collect();
    Setting::enumeration(
        "Tracking mode applied on recall (cannot be read back)",
        &modes,
    )
    .no_readback()
}

/// The Tiny 2 Lite's settings (4.3), actions (4.4) and limits.
pub fn description() -> Description {
    // U-18: only the start modes the vendor app confirms; another byte shows as raw:<n>
    let start_modes = super::decode::START_MODE.map(|(name, _)| name);
    let mut d = Description::default()
        .setting("asleep", Setting::boolean("Asleep").readonly())
        .setting("on_air.active", Setting::boolean("On air").readonly())
        .setting(
            "on_air.apps",
            Setting::list(
                "Applications using the camera",
                &[("name", Setting::string("Process name", 255, false))],
            ),
        )
        .setting(
            "gimbal.pan",
            Setting::new(SettingType::Number, "Pan")
                .unit(Unit::Deg)
                .precision(0.1)
                .readonly()
                .live("pose"),
        )
        .setting(
            "gimbal.tilt",
            Setting::new(SettingType::Number, "Tilt")
                .unit(Unit::Deg)
                .precision(0.1)
                .readonly()
                .live("pose"),
        )
        .setting(
            "gimbal.invert",
            w(Setting::boolean("Reverse the pan direction")),
        )
        .setting(
            "zoom.factor",
            w(Setting::number("Zoom", 1.0, 4.0)
                .unit(Unit::Factor)
                .precision(0.01)),
        )
        .setting(
            "zoom.field_of_view",
            Setting::enumeration("Field of view", &["wide", "medium", "narrow", "custom"])
                .writable_only(&["wide", "medium", "narrow"])
                .asleep(Asleep::Ignored)
                .settle_ms(SETTLE_MS),
        )
        .setting(
            "tracking.mode",
            w(Setting::enumeration("Tracking mode", &MODES)),
        )
        .setting(
            "tracking.profile",
            w(Setting::enumeration(
                "Tracking profile",
                &["standard", "headroom", "sport"],
            )),
        )
        .setting(
            "tracking.speed",
            w(Setting::enumeration(
                "Tracking speed",
                &["lazy", "slow", "normal", "fast", "very_fast", "auto"],
            )),
        )
        .setting(
            "tracking.target.detected",
            Setting::boolean("Target detected").readonly(),
        )
        .setting(
            "tracking.target.box",
            Setting::composite(
                SettingType::Box,
                "Target box",
                &[("left", 0.0), ("top", 0.0), ("right", 0.0), ("bottom", 0.0)],
                &[("left", 1.0), ("top", 1.0), ("right", 1.0), ("bottom", 1.0)],
            )
            .unit(Unit::Fraction)
            .precision(0.01)
            .readonly()
            .nullable()
            .live("target"),
        )
        .setting(
            "framing.auto_zoom",
            w(Setting::boolean("Automatic framing zoom")),
        )
        .setting(
            "framing.size",
            w(Setting::enumeration(
                "Framing size",
                &[
                    "long_shot",
                    "medium_long_shot",
                    "medium_shot",
                    "medium_close_up",
                    "close_up",
                    "big_close_up",
                ],
            )),
        )
        .setting(
            "framing.zoom_speed",
            w(Setting::enumeration(
                "Framing zoom speed",
                &["slow", "medium", "fast"],
            )),
        )
        .setting(
            "framing.offset.x",
            w(Setting::number("Framing offset x", -0.16, 0.16)
                .unit(Unit::Fraction)
                .precision(0.01)),
        )
        .setting(
            "framing.offset.y",
            w(Setting::number("Framing offset y", -0.16, 0.16)
                .unit(Unit::Fraction)
                .precision(0.01)),
        )
        .setting(
            "framing.part",
            w(Setting::enumeration(
                "Framed part",
                &["normal", "head_removal", "lower_body"],
            )),
        )
        .setting(
            "framing.max_crop",
            w(Setting::number("Maximum framing zoom", 1.0, 4.0)
                .unit(Unit::Factor)
                .precision(0.1)),
        )
        .setting(
            "framing.context_padding",
            w(Setting::number("Framing context padding", 1.0, 3.0)
                .unit(Unit::Factor)
                .precision(0.1)),
        )
        .setting(
            "framing.reference.x",
            w(Setting::number("Subject position x", 0.0, 1.0)
                .unit(Unit::Fraction)
                .precision(0.01)),
        )
        .setting(
            "framing.reference.y",
            w(Setting::number("Subject position y", 0.0, 1.0)
                .unit(Unit::Fraction)
                .precision(0.01)),
        )
        .setting(
            "gestures.target_lock",
            w(Setting::boolean("Gesture: target lock")),
        )
        .setting("gestures.zoom", w(Setting::boolean("Gesture: zoom")))
        .setting(
            "gestures.zoom_ratio",
            w(Setting::number("Gesture zoom ratio", 1.0, 4.0)
                .unit(Unit::Factor)
                .step(0.1)
                .precision(0.1)),
        )
        .setting(
            "gestures.dynamic_zoom",
            w(Setting::boolean("Gesture: dynamic zoom")),
        )
        .setting(
            "gestures.direction_change",
            w(Setting::boolean("Gesture: reverse the dynamic zoom")),
        )
        .setting("zone.enabled", w(Setting::boolean("Zone tracking")))
        .setting(
            "zone.follow",
            w(Setting::boolean("Zone: follow the target")),
        )
        .setting(
            "zone.area.pan",
            angle_range("Zone pan range", -150.0, 150.0),
        )
        .setting(
            "zone.area.tilt",
            angle_range("Zone tilt range", -70.0, 90.0),
        )
        .setting("zone.return", pose("Zone return pose").readonly())
        .setting(
            "hand.side",
            w(Setting::enumeration("Hand", &["left", "right"])),
        )
        .setting(
            "hand.area.pan",
            angle_range("Hand tracking pan range", -150.0, 150.0),
        )
        .setting(
            "hand.area.tilt",
            angle_range("Hand tracking tilt range", -70.0, 90.0),
        )
        .setting(
            "hand.return_after",
            w(Setting::new(SettingType::Number, "Hand return after")
                .min(0.0)
                .unit(Unit::Seconds)
                .precision(0.1)),
        )
        .setting(
            "hand.move_gimbal",
            w_no_readback(Setting::boolean("Hand tracking moves the gimbal")),
        )
        .setting(
            "hand.return",
            pose("Hand return pose").readonly().nullable(),
        )
        .setting(
            "presets",
            Setting::list(
                "Presets",
                &[("slot", slot()), ("name", name()), ("pose", pose("Pose"))],
            ),
        )
        .setting(
            "views",
            Setting::list(
                "Views",
                &[("id", view_id()), ("name", name()), ("pose", pose("Pose"))],
            ),
        )
        .setting(
            "exposure.mode",
            w(Setting::enumeration("Exposure", &["auto", "manual"])),
        )
        .setting(
            "exposure.region",
            w(Setting::enumeration(
                "Exposure metering",
                &["face", "global"],
            )),
        )
        .setting(
            "exposure.time",
            // the camera's unit is 100 µs (capture 01); 44990 µs read back as 44900 (CAM-5)
            w(Setting::number("Exposure time", 100.0, 250_000.0)
                .step(100.0)
                .unit(Unit::Microseconds)
                .precision(1.0))
            .requires("exposure.mode", json!("manual"))
            .default_value(json!(33_000)),
        )
        .setting(
            "exposure.gain",
            // the camera does not keep a gain written while the exposure is automatic, and its
            // automatic exposure read up to 71, above the range (measured 2026-11-26, #357)
            uvc("Gain", 1.0, 64.0, 1.0).requires("exposure.mode", json!("manual")),
        )
        .setting(
            "exposure.compensation",
            uvc("Exposure compensation", 0.0, 18.0, 9.0),
        )
        .setting("exposure.hdr", w(Setting::boolean("HDR")))
        .setting(
            "exposure.anti_flicker",
            w(
                // U-25: the camera's 3 (automatic) was never seen; it shows as raw:3
                Setting::enumeration("Anti-flicker", &["off", "50hz", "60hz"]),
            ),
        )
        .setting("image.brightness", uvc("Brightness", 0.0, 100.0, 50.0))
        .setting("image.contrast", uvc("Contrast", 0.0, 100.0, 50.0))
        .setting("image.saturation", uvc("Saturation", 0.0, 100.0, 50.0))
        .setting("image.hue", uvc("Hue", 0.0, 100.0, 50.0))
        .setting("image.sharpness", uvc("Sharpness", 0.0, 100.0, 50.0))
        .setting(
            "image.white_balance.auto",
            w(Setting::boolean("Automatic white balance")).default_value(json!(true)),
        )
        .setting(
            "image.white_balance.temperature",
            w(
                Setting::number("White balance temperature", 2000.0, 10_000.0)
                    .step(100.0)
                    .unit(Unit::Kelvin)
                    .precision(1.0),
            )
            .requires("image.white_balance.auto", json!(false))
            // no live topic `auto`: the camera's temperature is not readable under the automatic
            // white balance (it reports the last manual one), so the leaf is `unread` then
            // (measured 2026-12-03, #386)
            .default_value(json!(5000)),
        )
        .setting("image.mirror", w(Setting::boolean("Mirror")))
        .setting(
            "image.frame_rate",
            Setting::number("Frame rate", 30.0, 60.0)
                .unit(Unit::Fps)
                .readonly(),
        )
        .setting(
            "focus.mode",
            w(Setting::enumeration(
                "Focus",
                &["continuous", "single", "manual"],
            )),
        )
        .setting(
            "focus.region",
            w(Setting::enumeration("Focus region", &["face", "global"])),
        )
        .setting(
            "focus.position",
            uvc("Focus position", 0.0, 100.0, 0.0).requires("focus.mode", json!("manual")),
        )
        .setting(
            "audio.enabled",
            w(Setting::boolean("Microphone")).warning(Warning::Restart),
        )
        // the string of the video control interface (#90): Linux shows its first 11 characters
        // in the V4L2 card name `OBSBOT Tiny 2 Lite: <name>` (measured 2026-12-05); writing it
        // always restarts the camera, also with the name it has
        .setting(
            "usb.name",
            w(Setting::string(
                "USB name",
                super::commands::USB_NAME_MAX as u32,
                true,
            ))
            .default_value(json!(super::commands::USB_NAME_DEFAULT))
            .warning(Warning::Restart),
        )
        .setting(
            "audio.volume",
            w(Setting::number("Microphone volume", 0.0, 100.0)
                .step(1.0)
                .unit(Unit::Percent)
                .precision(1.0)),
        )
        .setting(
            "audio.noise_reduction",
            w(Setting::enumeration(
                "Noise reduction",
                &["off", "weak", "medium", "strong"],
            )),
        )
        .setting(
            "audio.auto_gain",
            w(Setting::boolean("Automatic microphone gain")),
        )
        .setting(
            "audio.in_sleep",
            w(Setting::boolean("Microphone while asleep")),
        )
        .setting(
            "led.brightness",
            w(Setting::number("LED brightness", 0.0, 3.0)
                .step(1.0)
                .precision(1.0)),
        )
        // A blink written asleep leaves the LED dark after the wake until the camera restarts
        // (measured 2026-11-26, #369): refused with `asleep` (5.7).
        .setting(
            "led.blink",
            w_no_readback(Setting::boolean("LED blink")).asleep(Asleep::Ignored),
        )
        .setting("sleep.auto.enabled", w(Setting::boolean("Auto-sleep")))
        .setting(
            "sleep.auto.seconds",
            w(Setting::number("Auto-sleep after", 1.0, 32_767.0)
                .step(1.0)
                .unit(Unit::Seconds)
                .precision(1.0)),
        )
        .setting(
            "sleep.background",
            w(
                Setting::enumeration("Sleep background", &["black", "image", "own_image"])
                    .writable_only(&["black", "image"]),
            ),
        )
        .setting(
            "sleep.background_mirror",
            w(Setting::boolean("Mirror the sleep background")),
        )
        .setting(
            "sleep.wake_zoom",
            w(Setting::number("Zoom at wake", 1.0, 4.0)
                .unit(Unit::Factor)
                .precision(0.01))
            .no_effect(),
        )
        .setting(
            "power_on.mode",
            w(Setting::enumeration("Tracking mode at power-on", &MODES)),
        )
        .setting(
            "power_on.start.source",
            Setting::enumeration(
                "Initial state source",
                &["own", "preset_0", "preset_1", "preset_2"],
            )
            .readonly(),
        )
        .setting("power_on.start.pose", pose("Initial pose").readonly())
        .setting(
            "power_on.start.mode",
            w(
                // U-18: only the start modes recorded as written by the vendor app, and
                // upper_body, seen applied at power-on (measured 2026-12-05), are writable
                // (PX-U-18 for the others)
                Setting::enumeration("Initial tracking mode", &start_modes).writable_only(&[
                    "normal",
                    "upper_body",
                    "unset",
                ]),
            ),
        )
        // #89: the start picture settings of the initial-state block, applied at power-on
        // (measured 2026-12-05). `null`: not set, the camera keeps the live value at power-on
        .setting(
            "power_on.settings.tracking.profile",
            w(
                // the block has no headroom (its sport is 1, not the live 2)
                Setting::enumeration("Tracking profile at power-on", &["standard", "sport"])
                    .writable_null(),
            ),
        )
        .setting(
            "power_on.settings.focus.mode",
            w(
                // manual (byte 2 = 0) only reads: its position bytes are not written
                Setting::enumeration("Focus at power-on", &["continuous", "manual"])
                    .writable_only(&["continuous"])
                    .writable_null(),
            ),
        )
        .setting(
            "power_on.settings.focus.region",
            w(Setting::enumeration("Focus region at power-on", &["face", "global"]).nullable())
                .requires("power_on.settings.focus.mode", json!("continuous")),
        )
        .setting(
            "power_on.settings.exposure.mode",
            w(
                // manual (byte 6 = 0) only reads: its shutter and ISO bytes are not written
                Setting::enumeration("Exposure at power-on", &["auto", "manual"])
                    .writable_only(&["auto"])
                    .writable_null(),
            ),
        )
        .setting(
            "power_on.settings.exposure.region",
            w(
                Setting::enumeration("Exposure metering at power-on", &["face", "global"])
                    .nullable(),
            )
            .requires("power_on.settings.exposure.mode", json!("auto")),
        )
        .setting(
            "power_on.settings.exposure.compensation",
            w(
                Setting::number("Exposure compensation at power-on", 0.0, 18.0)
                    .step(1.0)
                    .precision(1.0)
                    .nullable(),
            )
            .requires("power_on.settings.exposure.mode", json!("auto")),
        )
        // read and cleared only: a block with manual white balance at 5000 K made the camera
        // apply none of the start settings at power-on, one with 3800 K applied (1.5.0-rc.2
        // check, 2026-12-05); which temperatures the firmware takes is unknown. `null` clears
        // the group (byte 13 `ff`), the temperature with it
        .setting(
            "power_on.settings.image.white_balance.auto",
            w(Setting::boolean("Automatic white balance at power-on")
                .readonly()
                .writable_null()),
        )
        .setting(
            "power_on.settings.image.white_balance.temperature",
            Setting::number("White balance temperature at power-on", 2000.0, 10_000.0)
                .step(100.0)
                .unit(Unit::Kelvin)
                .precision(1.0)
                .nullable()
                .readonly()
                .requires("power_on.settings.image.white_balance.auto", json!(false)),
        )
        .setting(
            "power_on.settings.image.contrast",
            start_image("Contrast at power-on"),
        )
        .setting(
            "power_on.settings.image.saturation",
            start_image("Saturation at power-on"),
        )
        .setting(
            "power_on.settings.image.sharpness",
            start_image("Sharpness at power-on"),
        )
        .setting(
            "power_on.settings.image.hue",
            start_image("Hue at power-on"),
        )
        .action(
            "gimbal.move",
            Action::new("Move the gimbal", Asleep::Unknown)
                .param(
                    "pan",
                    Setting::number("Pan", -150.0, 150.0)
                        .unit(Unit::Deg)
                        .precision(0.1)
                        .optional(),
                )
                .param(
                    "tilt",
                    Setting::number("Tilt", -70.0, 90.0)
                        .unit(Unit::Deg)
                        .precision(0.1)
                        .optional(),
                )
                .param(
                    // U-9: 100 °/s arrives (#98); 180 °/s does not move the gimbal at all
                    // (2026-11-25, CAM-17); narrowed to the measured one (spec 9.3)
                    "speed",
                    Setting::number("Speed", 1.0, 100.0)
                        .unit(Unit::DegPerSecond)
                        .precision(0.1)
                        .optional(),
                )
                .param(
                    // #80: the move takes about 1.2 times this; 100 ms behaves like a plain move
                    "time",
                    Setting::number("Time", 0.5, 10.0)
                        .unit(Unit::Seconds)
                        .step(0.1)
                        .optional(),
                ),
        )
        .action(
            "gimbal.stop",
            Action::new("Stop the gimbal", Asleep::Unknown),
        )
        .action(
            "gimbal.turn",
            Action::new("Turn the gimbal", Asleep::Unknown)
                .param(
                    "pan_speed",
                    Setting::number("Pan speed", -178.0, 178.0)
                        .unit(Unit::DegPerSecond)
                        .precision(0.1)
                        .optional(),
                )
                .param(
                    "tilt_speed",
                    Setting::number("Tilt speed", -178.0, 178.0)
                        .unit(Unit::DegPerSecond)
                        .precision(0.1)
                        .optional(),
                )
                .param(
                    "keep",
                    Setting::boolean("Keep turning after the connection closes").optional(),
                ),
        )
        .action(
            "zoom.move",
            Action::new("Zoom at a speed", Asleep::Unknown)
                .param(
                    "factor",
                    Setting::number("Zoom", 1.0, 4.0)
                        .unit(Unit::Factor)
                        .precision(0.01),
                )
                .param(
                    "speed",
                    Setting::enumeration("Speed", &["slow", "medium", "fast"]),
                ),
        )
        .action("zoom.stop", Action::new("Stop zooming", Asleep::Unknown))
        .action(
            "preset.save",
            Action::new("Save a preset", Asleep::Ignored)
                .param("slot", slot())
                .param("name", name().optional())
                .param("pose", pose("Pose").optional())
                .param("mode", preset_mode(false).optional()),
        )
        .action(
            "preset.set_mode",
            Action::new("Set a preset's recall actions", Asleep::Unknown)
                .param("slot", slot())
                .param("mode", preset_mode(true))
                .param(
                    "tracking_profile",
                    Setting::enumeration("Tracking profile on recall", &["standard", "sport"])
                        .optional(),
                )
                .param(
                    "focus_mode",
                    Setting::enumeration("Focus on recall", &["continuous", "manual"])
                        .writable_only(&["continuous"])
                        .optional(),
                )
                .param(
                    "focus_region",
                    Setting::enumeration("Focus region on recall", &["face", "global"]).optional(),
                )
                .param(
                    "exposure_mode",
                    Setting::enumeration("Exposure on recall", &["auto", "manual"])
                        .writable_only(&["auto"])
                        .optional(),
                )
                .param(
                    "exposure_region",
                    Setting::enumeration("Exposure metering on recall", &["face", "global"])
                        .optional(),
                )
                .param(
                    "exposure_compensation",
                    Setting::number("Exposure compensation on recall", 0.0, 18.0)
                        .step(1.0)
                        .precision(1.0)
                        .optional(),
                )
                .param(
                    "white_balance_auto",
                    Setting::boolean("Automatic white balance on recall").optional(),
                )
                .param(
                    "white_balance_temperature",
                    Setting::number("White balance temperature on recall", 2000.0, 10_000.0)
                        .step(100.0)
                        .unit(Unit::Kelvin)
                        .precision(1.0)
                        .optional(),
                )
                .param(
                    "contrast",
                    Setting::number("Contrast on recall", 0.0, 100.0)
                        .step(1.0)
                        .precision(1.0)
                        .optional(),
                )
                .param(
                    "saturation",
                    Setting::number("Saturation on recall", 0.0, 100.0)
                        .step(1.0)
                        .precision(1.0)
                        .optional(),
                )
                .param(
                    "sharpness",
                    Setting::number("Sharpness on recall", 0.0, 100.0)
                        .step(1.0)
                        .precision(1.0)
                        .optional(),
                )
                .param(
                    "hue",
                    Setting::number("Hue on recall", 0.0, 100.0)
                        .step(1.0)
                        .precision(1.0)
                        .optional(),
                )
                .param(
                    "clear",
                    Setting::boolean("Clear picture settings on recall").optional(),
                ),
        )
        .action(
            "preset.recall",
            Action::new("Recall a preset", Asleep::Unknown)
                .param("slot", slot())
                .param(
                    // #80: the speed scalar follows speed / 50 up to 50 °/s only
                    "speed",
                    Setting::number("Speed", 10.0, 50.0)
                        .unit(Unit::DegPerSecond)
                        .precision(0.1)
                        .optional(),
                ),
        )
        .action(
            "preset.rename",
            Action::new("Rename a preset", Asleep::Unknown)
                .param("slot", slot())
                .param("name", name()),
        )
        .action(
            "preset.delete",
            Action::new("Delete a preset", Asleep::Unknown).param("slot", slot()),
        )
        .action(
            "view.save",
            Action::new("Save a view", Asleep::Ignored)
                .param("name", name())
                .param("pose", pose("Pose").optional())
                .result("id", view_id()),
        )
        .action(
            "view.go",
            Action::new("Go to a view", Asleep::Unknown).param("id", view_id()),
        )
        .action(
            "view.rename",
            Action::new("Rename a view", Asleep::Unknown)
                .param("id", view_id())
                .param("name", name()),
        )
        .action(
            "view.delete",
            Action::new("Delete a view", Asleep::Unknown).param("id", view_id()),
        )
        .action(
            "zone.return_here",
            Action::new("Set the zone return pose here", Asleep::Ignored),
        )
        .action(
            "zone.go_return",
            Action::new("Go to the zone return pose", Asleep::Unknown),
        )
        .action(
            "hand.return_here",
            Action::new("Set the hand return pose here", Asleep::Ignored),
        )
        .action(
            "hand.go_return",
            Action::new("Go to the hand return pose", Asleep::Unknown),
        )
        .action(
            "hand.return_clear",
            Action::new("Clear the hand return pose", Asleep::Unknown),
        )
        .action(
            "hand.area_reset",
            Action::new("Reset the hand tracking area", Asleep::Unknown),
        )
        .action(
            "power_on.set_pose",
            Action::new("Set the initial pose", Asleep::Unknown).param("pose", pose("Pose")),
        )
        .action(
            "power_on.use_current",
            Action::new("Use the current pose as the initial pose", Asleep::Ignored),
        )
        .action(
            "power_on.use_preset",
            Action::new("Use a preset as the initial pose", Asleep::Unknown).param("slot", slot()),
        )
        .action(
            "power_on.go",
            Action::new("Go to the initial pose", Asleep::Ignored),
        )
        .action(
            "sleep.background.upload",
            Action::new("Upload a sleep background image", Asleep::Unknown)
                .param("path", Setting::string("Image file", 1024, false))
                .param(
                    "slot",
                    Setting::number("Image slot", 0.0, 3.0).step(1.0).optional(),
                ),
        )
        .action(
            "sleep.background.download",
            Action::new("Download a sleep background image", Asleep::Unknown)
                .param("path", Setting::string("Save to", 1024, false))
                .param(
                    "slot",
                    Setting::number("Image slot", 0.0, 3.0).step(1.0).optional(),
                ),
        )
        .action("sleep", Action::new("Sleep", Asleep::Unknown))
        .action("wake", Action::new("Wake", Asleep::Accepted))
        .action(
            "factory_reset",
            Action::new("Factory reset", Asleep::Unknown)
                .param("confirm", Setting::boolean("Confirm"))
                .warning(Warning::Destructive)
                .warning(Warning::Restart),
        )
        .limit("presets", 3);
    // CAM-2 (measured 2026-11-25): written while asleep, these read back after the wake
    for leaf in ASLEEP_ACCEPTED {
        if let Some(s) = d.settings.get_mut(leaf) {
            s.asleep = Some(Asleep::Accepted);
        }
    }
    d
}

/// The leaves the camera keeps when they are written while it sleeps: each read back the value
/// written asleep after the wake (CAM-2, measured 2026-11-25 with
/// `live_cam_2_cam_3_cam_22_asleep`). The others stay `unknown` (`zoom.field_of_view` is
/// `ignored`): among them `exposure.time` (written as 44990, before its step of 100 µs, so the
/// value read back was not the value written) and `zoom.factor` (not kept, but in a state where
/// zoom writes failed awake as well, CAM-36).
pub const ASLEEP_ACCEPTED: [&str; 46] = [
    "audio.auto_gain",
    "audio.in_sleep",
    "audio.noise_reduction",
    "audio.volume",
    "exposure.compensation",
    "exposure.gain",
    "exposure.hdr",
    "exposure.mode",
    "exposure.region",
    "focus.mode",
    "focus.region",
    "framing.auto_zoom",
    "framing.offset.x",
    "framing.offset.y",
    "framing.part",
    "framing.size",
    "framing.zoom_speed",
    "gestures.direction_change",
    "gestures.dynamic_zoom",
    "gestures.target_lock",
    "gestures.zoom",
    "gestures.zoom_ratio",
    "gimbal.invert",
    "hand.return_after",
    "hand.side",
    "image.brightness",
    "image.contrast",
    "image.hue",
    "image.mirror",
    "image.saturation",
    "image.sharpness",
    "image.white_balance.auto",
    "image.white_balance.temperature",
    "led.brightness",
    "power_on.mode",
    "power_on.start.mode",
    "sleep.auto.enabled",
    "sleep.auto.seconds",
    "sleep.background",
    "sleep.background_mirror",
    "sleep.wake_zoom",
    "tracking.mode",
    "tracking.profile",
    "tracking.speed",
    "zone.enabled",
    "zone.follow",
];

#[cfg(test)]
mod tests;
