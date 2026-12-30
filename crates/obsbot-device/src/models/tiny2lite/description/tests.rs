use super::*;
use obsbot_proto::validate::check_description;
use std::collections::BTreeSet;

#[test]
fn the_description_is_consistent() {
    assert_eq!(check_description(&description()), Vec::<String>::new());
}

/// Every leaf of the state model of 4.3 (the rows of the field ledger without the daemon's
/// `available`, `pending` and `unread`) and every action of 4.4, and nothing else.
#[test]
fn it_has_exactly_the_paths_and_actions_of_the_spec() {
    const LEAVES: [&str; 89] = [
        "asleep",
        "audio.auto_gain",
        "audio.enabled",
        "audio.in_sleep",
        "audio.noise_reduction",
        "audio.volume",
        "exposure.anti_flicker",
        "exposure.compensation",
        "exposure.gain",
        "exposure.hdr",
        "exposure.mode",
        "exposure.region",
        "exposure.time",
        "focus.mode",
        "focus.position",
        "focus.region",
        "framing.auto_zoom",
        "framing.context_padding",
        "framing.max_crop",
        "framing.offset.x",
        "framing.offset.y",
        "framing.part",
        "framing.reference.x",
        "framing.reference.y",
        "framing.size",
        "framing.zoom_speed",
        "gestures.direction_change",
        "gestures.dynamic_zoom",
        "gestures.target_lock",
        "gestures.zoom",
        "gestures.zoom_ratio",
        "gimbal.invert",
        "gimbal.pan",
        "gimbal.tilt",
        "hand.area.pan",
        "hand.area.tilt",
        "hand.move_gimbal",
        "hand.return",
        "hand.return_after",
        "hand.side",
        "image.brightness",
        "image.contrast",
        "image.frame_rate",
        "image.hue",
        "image.mirror",
        "image.saturation",
        "image.sharpness",
        "image.white_balance.auto",
        "image.white_balance.temperature",
        "led.blink",
        "led.brightness",
        "on_air.active",
        "on_air.apps",
        "power_on.mode",
        "power_on.settings.exposure.compensation",
        "power_on.settings.exposure.mode",
        "power_on.settings.exposure.region",
        "power_on.settings.focus.mode",
        "power_on.settings.focus.region",
        "power_on.settings.image.contrast",
        "power_on.settings.image.hue",
        "power_on.settings.image.saturation",
        "power_on.settings.image.sharpness",
        "power_on.settings.image.white_balance.auto",
        "power_on.settings.image.white_balance.temperature",
        "power_on.settings.tracking.profile",
        "power_on.start.mode",
        "power_on.start.pose",
        "power_on.start.source",
        "presets",
        "sleep.auto.enabled",
        "sleep.auto.seconds",
        "sleep.background",
        "sleep.background_mirror",
        "sleep.wake_zoom",
        "tracking.mode",
        "tracking.profile",
        "tracking.speed",
        "tracking.target.box",
        "tracking.target.detected",
        "usb.name",
        "views",
        "zone.area.pan",
        "zone.area.tilt",
        "zone.enabled",
        "zone.follow",
        "zone.return",
        "zoom.factor",
        "zoom.field_of_view",
    ];
    const ACTIONS: [&str; 29] = [
        "factory_reset",
        "gimbal.move",
        "gimbal.stop",
        "gimbal.turn",
        "hand.area_reset",
        "hand.go_return",
        "hand.return_clear",
        "hand.return_here",
        "power_on.go",
        "power_on.set_pose",
        "power_on.use_current",
        "power_on.use_preset",
        "preset.delete",
        "preset.recall",
        "preset.rename",
        "preset.save",
        "preset.set_mode",
        "sleep",
        "sleep.background.download",
        "sleep.background.upload",
        "view.delete",
        "view.go",
        "view.rename",
        "view.save",
        "wake",
        "zone.go_return",
        "zone.return_here",
        "zoom.move",
        "zoom.stop",
    ];
    let d = description();
    assert_eq!(
        d.settings.keys().map(String::as_str).collect::<Vec<_>>(),
        LEAVES
    );
    assert_eq!(
        d.actions.keys().map(String::as_str).collect::<Vec<_>>(),
        ACTIONS
    );
    assert_eq!(d.limits.get("presets"), Some(&3));
}

/// #105: the camera cannot report a preset's tracking mode, so the description must not
/// promise a readback (a client would otherwise wait for one to settle).
#[test]
fn a_preset_tracking_mode_param_has_no_readback() {
    let d = description();
    for action in ["preset.save", "preset.set_mode"] {
        assert!(!d.actions[action].params["mode"].readback, "{action}");
    }
}

#[test]
fn readback_false_and_asleep_values_follow_section_8_8() {
    let d = description();
    let no_readback: Vec<&String> = d
        .settings
        .iter()
        .filter(|(_, s)| !s.readback)
        .map(|(k, _)| k)
        .collect();
    assert_eq!(no_readback, ["hand.move_gimbal", "led.blink"]);
    assert_eq!(
        d.settings["zoom.field_of_view"].asleep,
        Some(Asleep::Ignored)
    );
    // #369: a blink written asleep sticks the LED dark until a camera restart
    assert_eq!(d.settings["led.blink"].asleep, Some(Asleep::Ignored));
    assert_eq!(d.actions["power_on.go"].asleep, Asleep::Ignored);
    assert_eq!(d.actions["wake"].asleep, Asleep::Accepted);
    for pose_taking in [
        "preset.save",
        "view.save",
        "power_on.use_current",
        "zone.return_here",
        "hand.return_here",
    ] {
        assert_eq!(
            d.actions[pose_taking].asleep,
            Asleep::Ignored,
            "{pose_taking} (CAM-22)"
        );
    }
    for (path, s) in &d.settings {
        if s.settable() && s.readback {
            assert_eq!(s.settle_ms, Some(SETTLE_MS), "{path}");
        }
    }
}

/// `focus.position` moves the lens: measured on the camera with a sharpness metric on the
/// video frames, position 0 gave about 400-540 and 100 about 10-16, through the UVC control
/// and the native frame alike (#99, 2026-12-03). `no_effect` would make `check-model.sh`
/// check the leaf by readback only and tell clients it does nothing, which is wrong.
#[test]
fn manual_focus_position_is_not_marked_as_without_effect() {
    let d = description();
    assert!(!d.settings["focus.position"].no_effect);
}

/// The camera holds the exposure time in 100 µs units (capture 01): a time between two
/// steps would be sent rounded down and read back as another value (CAM-5, 2026-11-25:
/// 44990 read 44900), so `set` refuses it instead.
#[test]
fn an_exposure_time_between_two_steps_is_refused() {
    use obsbot_proto::validate::{Fit, check_value};
    let d = description();
    let time = &d.settings["exposure.time"];
    assert!(check_value(time, &json!(44_900), Fit::Write).is_ok());
    assert!(check_value(time, &json!(100), Fit::Write).is_ok());
    let (code, why) = check_value(time, &json!(44_990), Fit::Write).unwrap_err();
    assert_eq!(code, obsbot_proto::ErrorCode::OutOfRange, "{why}");
}

/// Every mark names something the description has, and every row of 9.3 is marked.
#[test]
fn every_unbacked_mark_resolves_and_every_row_of_9_3_is_marked() {
    let d = description();
    for (key, row) in UNBACKED {
        let (base, aspect) = key
            .split_once('#')
            .map_or((*key, None), |(b, a)| (b, Some(a)));
        let (base, value) = base
            .split_once('=')
            .map_or((base, None), |(b, v)| (b, Some(v)));
        let (base, bound) = base
            .split_once('@')
            .map_or((base, None), |(b, x)| (b, Some(x)));
        let setting = match base.strip_prefix("do:") {
            Some(rest) => {
                let (action, param) = match d.actions.get(rest) {
                    Some(_) => (rest, None),
                    None => rest
                        .rsplit_once('.')
                        .map(|(a, p)| (a, Some(p)))
                        .expect("an action or action.param"),
                };
                let a = d
                    .actions
                    .get(action)
                    .unwrap_or_else(|| panic!("{key}: no action {action}"));
                param.map(|p| {
                    a.params
                        .get(p)
                        .unwrap_or_else(|| panic!("{key}: no parameter {p}"))
                })
            }
            None => Some(
                d.settings
                    .get(base)
                    .unwrap_or_else(|| panic!("{key}: no setting {base}")),
            ),
        };
        if let Some(v) = value {
            assert!(
                setting.is_some_and(|s| s.values.iter().any(|x| x == v)),
                "{key}: no value {v}"
            );
        }
        if let Some(b) = bound {
            let s = setting.expect("a bound belongs to a setting or parameter");
            let present = if b == "min" {
                s.min.is_some()
            } else {
                s.max.is_some()
            };
            assert!(present, "{key}: no bound {b}");
        }
        assert!(aspect.is_none_or(|a| !a.is_empty()), "{key}");
        assert!(row.starts_with("U-"), "{key}: {row}");
    }
    let rows: BTreeSet<&str> = UNBACKED.iter().map(|(_, r)| *r).collect();
    // CS-1 (2026-11-25) settled them all: kept and measured, removed (PX-U-5, PX-U-16,
    // PX-U-18, PX-U-19, U-25), narrowed (U-9) or applied (U-8)
    let want: BTreeSet<&str> = BTreeSet::new();
    assert_eq!(rows, want);
}

/// Every unconfirmed number names a bound, step or default the description has, so that
/// track A's ledger work and the W3 evidence-level test find each one.
#[test]
fn every_unconfirmed_number_is_in_the_description() {
    let d = description();
    for key in UNCONFIRMED {
        let (path, what) = key
            .split_once(['@', '#'])
            .unwrap_or_else(|| panic!("{key}: path@bound or path#aspect"));
        let s = d
            .settings
            .get(path)
            .unwrap_or_else(|| panic!("{key}: no setting {path}"));
        let present = match what {
            "min" => s.min.is_some(),
            "max" => s.max.is_some(),
            "step" => s.step.is_some(),
            "default" => s.default.is_some(),
            _ => false,
        };
        assert!(present, "{key}: the setting has no {what}");
    }
}
