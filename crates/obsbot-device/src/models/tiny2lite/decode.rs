// SPDX-License-Identifier: GPL-3.0-or-later
// Derived from Tiny4Linux (EUPL-1.2), used under EUPL-1.2 Article 5.

//! The Tiny 2 Lite's answers as leaf values (design spec 4.2, 4.3; field ledger
//! `docs/field-ledger.md`). Pure functions: bytes in, `leaf path → value` out.
//!
//! - Angles are converted to the units of 4.2 (pan positive = the camera's left, tilt positive
//!   = up; the camera's pitch is positive down) and every number is rounded to the precision of
//!   its setting where it is made (angles 0.1, zoom 0.01, fractions 0.01).
//! - A value the tables do not name is published as `raw:<n>` (4.2), never as a neighbouring
//!   value; a two-byte pair (the tracking mode) is `raw:<first byte * 256 + second byte>`.
//! - An answer too short for its layout, or a float that is not finite, is no answer
//!   (`None`): the group's read fails and its leaves go to `unread`.

use crate::contract::OnAir;
use crate::models::tiny2lite::presets::{self, Pose};
use obsbot_proto::Usb;
use obsbot_proto::Values;
use obsbot_proto::values::{number, raw, rounded};
use serde_json::{Map, Value, json};

/// The tracking modes and their (mode, sub-mode) pair: the short command `16 02 <m> <n>` and
/// status bytes 0x18 / 0x1c (capture 11).
pub const MODE_PAIRS: [(&str, [u8; 2]); 10] = [
    ("static", [0, 0]),
    ("normal", [2, 0]),
    ("upper_body", [2, 1]),
    ("close_up", [2, 2]),
    ("headless", [2, 3]),
    ("lower_body", [2, 4]),
    ("desk", [5, 0]),
    ("whiteboard", [4, 0]),
    ("hand", [3, 0]),
    ("group", [1, 0]),
];
/// `tracking.profile`: framed `0x0cc4`, status 0x24.
pub const PROFILE: [(&str, u8); 3] = [("standard", 0), ("headroom", 1), ("sport", 2)];
/// `tracking.speed`: framed `0x0944`, query `0x0984`.
pub const SPEED: [(&str, u8); 6] = [
    ("lazy", 0),
    ("slow", 1),
    ("normal", 2),
    ("fast", 3),
    ("very_fast", 4),
    ("auto", 5),
];
/// `framing.size`: framed `0x0ac4`, query `0x0b04`.
pub const FRAMING_SIZE: [(&str, u8); 6] = [
    ("long_shot", 0),
    ("medium_long_shot", 1),
    ("medium_shot", 2),
    ("medium_close_up", 3),
    ("close_up", 4),
    ("big_close_up", 5),
];
/// `framing.zoom_speed`: framed `0x0b44`, query `0x0b84`.
pub const ZOOM_SPEED: [(&str, u8); 3] = [("slow", 0), ("medium", 1), ("fast", 2)];
/// `framing.part`: framed `0x1584`, query `0x15c4`.
pub const PART: [(&str, u8); 3] = [("normal", 0), ("head_removal", 1), ("lower_body", 2)];
/// `zoom.field_of_view`: short `04 01 <v>`, status 0x11 (`custom` only reads).
pub const FIELD_OF_VIEW: [(&str, u8); 4] =
    [("wide", 0), ("medium", 1), ("narrow", 2), ("custom", 3)];
/// `audio.noise_reduction`: short `0a 01 <v>`, status 0x08.
pub const NOISE_REDUCTION: [(&str, u8); 4] =
    [("off", 0), ("weak", 1), ("medium", 2), ("strong", 3)];
/// `exposure.anti_flicker`: UVC power line frequency 0–2, status 0x03 (a 3 reads `raw:3`, U-25).
pub const ANTI_FLICKER: [(&str, u8); 3] = [("off", 0), ("50hz", 1), ("60hz", 2)];
/// `exposure.region` (short `03 01 <v>`, status 0x07) and `focus.region` (framed `0x3602`,
/// status 0x0d).
pub const REGION: [(&str, u8); 2] = [("global", 0), ("face", 1)];
/// `sleep.background`: short `0e 02 00 <v>`, status 0x1b (`own_image` only reads).
pub const SLEEP_BACKGROUND: [(&str, u8); 3] = [("black", 0), ("image", 1), ("own_image", 3)];
/// `hand.side`: framed `0x2244`, `0x0104` byte 2.
pub const HAND_SIDE: [(&str, u8); 2] = [("right", 0), ("left", 1)];
/// `focus.mode`: framed `0x3442` (u32), query `0x3642` word 0.
pub const FOCUS_MODE: [(&str, u8); 3] = [("continuous", 1), ("single", 2), ("manual", 3)];
/// `power_on.start.mode`: byte 0 of the initial-state block (`0x3e84` / `0x3e44`). Named are
/// only the bytes the vendor app confirms or a power-on showed (U-18): `normal` and `unset`
/// (capture 08), `close_up` (its "AI Close-up", measured 2026-11-25) and `upper_body` (applied
/// at power-on, measured 2026-12-05). Any other byte, one that Linux wrote and read back
/// included, shows as `raw:<n>`.
pub const START_MODE: [(&str, u8); 4] = [
    ("normal", 0x00),
    ("upper_body", 0x01),
    ("close_up", 0x02),
    ("unset", 0xfe),
];
/// `power_on.settings.tracking.profile`: block byte 1. Not the live encoding of
/// `tracking.profile` (there sport is 2): the block has no headroom, and sport is 1 (capture
/// 08b: 0; measured 2026-12-05: 1 applied as sport at power-on).
pub const START_PROFILE: [(&str, u8); 2] = [("standard", 0), ("sport", 1)];
/// `power_on.settings.focus.mode`: block byte 2 (1 continuous: capture 08b, measured
/// 2026-12-05; 0 manual focus at bytes 4-5: Inferred, read name only, never measured).
pub const START_FOCUS: [(&str, u8); 2] = [("manual", 0), ("continuous", 1)];
/// `power_on.settings.exposure.mode`: block byte 6 (1 auto: capture 08b, measured 2026-12-05;
/// 0 manual exposure at bytes 9-12: Inferred, read name only, never measured).
pub const START_EXPOSURE: [(&str, u8); 2] = [("manual", 0), ("auto", 1)];
/// The bytes of the initial-state block that hold the start picture settings (#89), as the
/// camera's handler reads them: a group's first byte `ff` is "not set".
pub mod start {
    pub const PROFILE: usize = 1;
    pub const FOCUS: usize = 2;
    pub const FOCUS_REGION: usize = 3;
    pub const EXPOSURE: usize = 6;
    pub const EXPOSURE_REGION: usize = 7;
    pub const COMPENSATION: usize = 8;
    pub const WHITE_BALANCE: usize = 13;
    pub const TEMPERATURE: usize = 14;
    /// contrast, saturation, sharpness, hue, one byte each
    pub const IMAGE: usize = 20;
    /// "not set" of every group but the exposure compensation
    pub const UNSET: u8 = 0xff;
    /// "not set" of the exposure compensation (byte 8)
    pub const UNSET_COMPENSATION: u8 = 0x80;
    /// byte 13: the manual white balance (the temperature at bytes 14-15 applies)
    pub const WB_MANUAL: u8 = 5;
    /// byte 13: the automatic white balance (Inferred, read name only: never measured)
    pub const WB_AUTO: u8 = 0;
    /// the highest exposure compensation (the live leaf's range, 0..18)
    pub const COMPENSATION_MAX: u8 = 18;
    /// the highest contrast, saturation, sharpness and hue the handler takes
    pub const IMAGE_MAX: u8 = 100;
}
/// The four image leaves of the start picture settings, in block order from [`start::IMAGE`].
pub const START_IMAGE: [&str; 4] = [
    "power_on.settings.image.contrast",
    "power_on.settings.image.saturation",
    "power_on.settings.image.sharpness",
    "power_on.settings.image.hue",
];

/// The name of `v` in `table`, else `raw:<v>`.
pub fn named(table: &[(&str, u8)], v: u8) -> Value {
    table
        .iter()
        .find(|(_, b)| *b == v)
        .map_or_else(|| raw(i64::from(v)), |(name, _)| json!(name))
}

/// The byte of `name` in `table` (the first, where two bytes read as one name).
pub fn byte_of(table: &[(&str, u8)], name: &str) -> Option<u8> {
    table.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// A flag byte: 0 false, 1 true, anything else `raw:<n>`.
pub fn flag(v: u8) -> Value {
    match v {
        0 => Value::Bool(false),
        1 => Value::Bool(true),
        other => raw(i64::from(other)),
    }
}

/// The tracking mode of a (mode, sub-mode) pair.
pub fn mode(pair: [u8; 2]) -> Value {
    MODE_PAIRS.iter().find(|(_, p)| *p == pair).map_or_else(
        || raw(i64::from(pair[0]) * 256 + i64::from(pair[1])),
        |(name, _)| json!(name),
    )
}

/// The (mode, sub-mode) pair of a tracking mode.
pub fn mode_pair(name: &str) -> Option<[u8; 2]> {
    MODE_PAIRS.iter().find(|(n, _)| *n == name).map(|(_, p)| *p)
}

fn angle(x: f64) -> Value {
    rounded(x, 0.1)
}

pub fn f32_at(d: &[u8], word: usize) -> Option<f64> {
    let bytes: [u8; 4] = d.get(word * 4..word * 4 + 4)?.try_into().ok()?;
    let v = f32::from_le_bytes(bytes);
    v.is_finite().then_some(f64::from(v))
}

/// A pose as published: `{pan, tilt, zoom}` rounded to 0.1, 0.1 and 0.01.
pub fn pose_value(p: &Pose) -> Value {
    json!({
        "pan": angle(f64::from(p.pan)),
        "tilt": angle(f64::from(p.tilt)),
        "zoom": rounded(f64::from(p.zoom), 0.01),
    })
}

fn range(min: f64, max: f64) -> Value {
    json!({ "min": angle(min), "max": angle(max) })
}

/// A pitch range (min, max) as the camera reports it (positive down) in the units of 4.2
/// (positive up): min and max swap and flip.
pub fn pitch_to_tilt_range(pitch: (f64, f64)) -> (f64, f64) {
    (-pitch.1 + 0.0, -pitch.0 + 0.0)
}

/// A tilt range in the units of 4.2 as the camera takes it (pitch): min and max swap and flip.
pub fn tilt_to_pitch_range(tilt: (f32, f32)) -> (f32, f32) {
    (-tilt.1 + 0.0, -tilt.0 + 0.0)
}

/// The status block (selector 6), group `status`. Offsets are those of the field ledger.
pub fn status(b: &[u8; 60]) -> Values {
    let auto_sleep = i16::from_le_bytes([b[0x0a], b[0x0b]]);
    let wake_zoom = u16::from_le_bytes([b[0x16], b[0x17]]);
    let power_on = b[0x20];
    let mut v = Values::new();
    let mut put = |path: &str, value: Value| {
        v.insert(path.to_string(), value);
    };
    put("asleep", flag(b[0x02]));
    put("exposure.anti_flicker", named(&ANTI_FLICKER, b[0x03]));
    put("exposure.hdr", flag(b[0x06]));
    put("exposure.region", named(&REGION, b[0x07]));
    put("audio.noise_reduction", named(&NOISE_REDUCTION, b[0x08]));
    put("sleep.auto.enabled", Value::Bool(auto_sleep >= 0));
    put(
        "sleep.auto.seconds",
        number(f64::from(auto_sleep.unsigned_abs())),
    );
    put("focus.region", named(&REGION, b[0x0d]));
    put("audio.in_sleep", flag(b[0x10]));
    put("zoom.field_of_view", named(&FIELD_OF_VIEW, b[0x11]));
    put("image.mirror", flag(b[0x13]));
    put(
        "sleep.wake_zoom",
        rounded(1.0 + 3.0 * f64::from(wake_zoom) / 100.0, 0.01),
    );
    put("tracking.mode", mode([b[0x18], b[0x1c]]));
    put("audio.auto_gain", flag(b[0x19]));
    put("sleep.background", named(&SLEEP_BACKGROUND, b[0x1b]));
    put("sleep.background_mirror", flag(b[0x1d]));
    put("image.frame_rate", number(f64::from(b[0x1f])));
    put(
        "power_on.mode",
        match mode([power_on >> 4, power_on & 0x0f]) {
            Value::String(s) if s.starts_with("raw:") => raw(i64::from(power_on)),
            named => named,
        },
    );
    put("led.brightness", number(f64::from(b[0x21])));
    put("tracking.profile", named(&PROFILE, b[0x24]));
    v
}

/// The answer to `0x0104` (12 bytes), group `gestures`.
pub fn gestures(d: &[u8]) -> Option<Values> {
    if d.len() < 12 {
        return None;
    }
    let mut v = Values::new();
    v.insert("hand.side".into(), named(&HAND_SIDE, d[2]));
    v.insert("gestures.target_lock".into(), flag(d[3]));
    v.insert("gestures.zoom".into(), flag(d[4]));
    v.insert("gestures.dynamic_zoom".into(), flag(d[5]));
    v.insert("gestures.direction_change".into(), flag(d[6]));
    v.insert(
        "gestures.zoom_ratio".into(),
        rounded(f64::from(d[7]) / 10.0, 0.1),
    );
    v.insert("zone.enabled".into(), flag(d[10]));
    v.insert("gimbal.invert".into(), flag(d[11]));
    Some(v)
}

/// The answer to `0x0043` on receiver 3, group `pose`: bytes 8–9 the pitch (positive down) and
/// 10–11 the yaw (positive left), i16 in hundredths of a degree.
pub fn pose(d: &[u8]) -> Option<Values> {
    let i16_at = |i: usize| d.get(i..i + 2).map(|b| i16::from_le_bytes([b[0], b[1]]));
    let pitch = f64::from(i16_at(8)?) / 100.0;
    let yaw = f64::from(i16_at(10)?) / 100.0;
    let mut v = Values::new();
    v.insert("gimbal.pan".into(), angle(yaw));
    v.insert("gimbal.tilt".into(), angle(-pitch + 0.0));
    Some(v)
}

/// Byte 26 of the answer to `0x0043`: `0x11` at rest, `0x41` while the gimbal turns to the sleep
/// pose (from the first answer after the camera starts to fall asleep) and from it after a wake.
/// Measured 2026-12-03 (#328): 9 of 9 answers of each of the two turns carry `0x41`, none of the
/// other 278 does, and a `gimbal.move` (about 1.5 s) leaves it at `0x11`. The camera still reports
/// `asleep: no` for that whole time.
pub fn sleep_turn(d: &[u8]) -> bool {
    d.get(26).is_some_and(|b| b & 0x40 != 0)
}

/// The zoom factor of the answer to `0x6804` (f32).
pub fn zoom_factor(d: &[u8]) -> Option<f64> {
    f32_at(d, 0)
}

/// The answer to `0x6804`, group `zoom`.
pub fn zoom(d: &[u8]) -> Option<Values> {
    let mut v = Values::new();
    v.insert("zoom.factor".into(), rounded(zoom_factor(d)?, 0.01));
    Some(v)
}

/// The answer to `0x01c4`, group `target`: `01 01 <detected> 01 00 00` and four f32 (left, top,
/// right, bottom as picture fractions). An answer that is not that (the single `00` of a camera
/// without a target) is no target: `detected` false, `box` null.
pub fn target(d: &[u8]) -> Values {
    let decoded = (|| {
        if d.len() < 22 || d[0] != 1 || d[2] > 1 {
            return None;
        }
        let mut b = [0f64; 4];
        for (i, c) in b.iter_mut().enumerate() {
            *c = f32_at(&d[6..], i)?;
        }
        Some((d[2] == 1, b))
    })();
    match decoded {
        Some((detected, [left, top, right, bottom])) => {
            let f = |x: f64| rounded(x, 0.01);
            let mut v = Values::new();
            v.insert("tracking.target.detected".into(), Value::Bool(detected));
            v.insert(
                "tracking.target.box".into(),
                json!({"left": f(left), "top": f(top), "right": f(right), "bottom": f(bottom)}),
            );
            v
        }
        None => no_target(),
    }
}

/// The target group when the camera answers that it has no target (a single `00`).
pub fn no_target() -> Values {
    let mut v = Values::new();
    v.insert("tracking.target.detected".into(), Value::Bool(false));
    v.insert("tracking.target.box".into(), Value::Null);
    v
}

/// The readback of one leaf of the group `framing` from the answer to its query.
pub fn framing(leaf: &str, d: &[u8]) -> Option<Value> {
    let byte = d.first().copied();
    Some(match leaf {
        "tracking.speed" => named(&SPEED, byte?),
        "framing.auto_zoom" => flag(byte?),
        "framing.size" => named(&FRAMING_SIZE, byte?),
        // a camera that was never set reports the speed itself: 10, 30 or 50 (#98)
        "framing.zoom_speed" => match byte? {
            10 => json!("slow"),
            30 => json!("medium"),
            50 => json!("fast"),
            other => named(&ZOOM_SPEED, other),
        },
        "framing.offset.x" | "framing.offset.y" => rounded(f32_at(d, 0)?, 0.01),
        "framing.part" => named(&PART, byte?),
        _ => return None,
    })
}

/// The answer to `0x3642` on receiver 2, group `focus`: u32 mode, u32 manual position.
pub fn focus(d: &[u8]) -> Option<Values> {
    let word = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            d.get(i * 4..i * 4 + 4)?.try_into().ok()?,
        ))
    };
    let mode = word(0)?;
    let position = word(1)?;
    let mut v = Values::new();
    v.insert(
        "focus.mode".into(),
        match u8::try_from(mode) {
            Ok(m) => named(&FOCUS_MODE, m),
            Err(_) => raw(i64::from(mode)),
        },
    );
    v.insert("focus.position".into(), number(f64::from(position)));
    Some(v)
}

/// The answer to `0x80c2` on receiver 2: `audio.volume`, i16.
pub fn volume(d: &[u8]) -> Option<Value> {
    let v = i16::from_le_bytes(d.get(..2)?.try_into().ok()?);
    Some(number(f64::from(v)))
}

/// `audio.enabled`: whether the camera's USB audio interface (class `01`) is there (U-23).
pub fn audio_enabled(usb: &Usb) -> Value {
    Value::Bool(usb.interfaces.iter().any(|c| c == "01"))
}

/// The UVC controls of the Tiny 2 Lite: leaf, V4L2 control id.
pub const UVC: [(&str, u32); 11] = [
    ("exposure.mode", 0x009a_0901),
    ("exposure.time", 0x009a_0902),
    ("exposure.gain", 0x0098_0913),
    ("exposure.compensation", 0x0098_091c),
    ("image.brightness", 0x0098_0900),
    ("image.contrast", 0x0098_0901),
    ("image.saturation", 0x0098_0902),
    ("image.hue", 0x0098_0903),
    ("image.sharpness", 0x0098_091b),
    ("image.white_balance.auto", 0x0098_090c),
    ("image.white_balance.temperature", 0x0098_091a),
];
/// The leaves of [`UVC`] that the group `uvc_exposure` reads, only while the exposure is
/// manual: the camera's value is not readable under automatic exposure (#366).
pub const UVC_EXPOSURE_VALUES: [&str; 2] = ["exposure.time", "exposure.gain"];
/// The leaves of [`UVC`] that the group `uvc_white_balance` reads, only while the automatic
/// white balance is off: the camera's temperature is not readable under the automatic white
/// balance (#386).
pub const UVC_WB_VALUES: [&str; 1] = ["image.white_balance.temperature"];
/// UVC zoom absolute (`zoom.factor` is written here, 0–100 for 1.0–4.0).
pub const ZOOM_ABSOLUTE: u32 = 0x009a_090d;
/// UVC focus absolute (`focus.position` is written here).
pub const FOCUS_ABSOLUTE: u32 = 0x009a_090a;
/// UVC continuous autofocus (`focus.mode` `manual` writes it off, `continuous` on, CAM-14).
pub const FOCUS_AUTO: u32 = 0x009a_090c;
/// UVC power line frequency (`exposure.anti_flicker` is written here).
pub const POWER_LINE: u32 = 0x0098_0918;

/// The value of a leaf of the group `uvc` from the V4L2 value of its control.
pub fn uvc(leaf: &str, v: i32) -> Value {
    match leaf {
        // V4L2 1 is manual; 0 (written by 0.13 for automatic) and 3 read as automatic (#97)
        "exposure.mode" => match v {
            1 => json!("manual"),
            0 | 3 => json!("auto"),
            other => raw(i64::from(other)),
        },
        // 100 µs units
        "exposure.time" => number(f64::from(v) * 100.0),
        "image.white_balance.auto" => match v {
            0 => Value::Bool(false),
            1 => Value::Bool(true),
            other => raw(i64::from(other)),
        },
        _ => number(f64::from(v)),
    }
}

/// The group `zone` from the answers to `0x4c44`, `0x4cc4` (pan min, max), `0x4d44`, `0x4dc4`
/// (pitch min, max), `0x4e44` (follow) and `0x4ec4` (return pose; its lead is always 0, so it
/// is never null).
pub fn zone(
    pan_min: &[u8],
    pan_max: &[u8],
    pitch_min: &[u8],
    pitch_max: &[u8],
    follow: &[u8],
    ret: &[u8],
) -> Option<Values> {
    let (tilt_min, tilt_max) = pitch_to_tilt_range((f32_at(pitch_min, 0)?, f32_at(pitch_max, 0)?));
    let mut v = Values::new();
    v.insert(
        "zone.area.pan".into(),
        range(f32_at(pan_min, 0)?, f32_at(pan_max, 0)?),
    );
    v.insert("zone.area.tilt".into(), range(tilt_min, tilt_max));
    v.insert("zone.follow".into(), flag(*follow.first()?));
    v.insert(
        "zone.return".into(),
        pose_value(&presets::parse_zone_return(ret)?),
    );
    Some(v)
}

/// The group `hand` from the answers to `0x2004` (yaw min, max, pitch min, max as f32; the
/// pan and tilt flags in bytes 22 and 23 are not read: PX-U-5) and `0x2504` (return pose,
/// lead −1 = none).
pub fn hand(area: &[u8], ret: &[u8]) -> Option<Values> {
    let (tilt_min, tilt_max) = pitch_to_tilt_range((f32_at(area, 2)?, f32_at(area, 3)?));
    let mut v = Values::new();
    v.insert(
        "hand.area.pan".into(),
        range(f32_at(area, 0)?, f32_at(area, 1)?),
    );
    v.insert("hand.area.tilt".into(), range(tilt_min, tilt_max));
    v.insert(
        "hand.return".into(),
        presets::parse_hand_return(ret)?.map_or(Value::Null, |p| pose_value(&p)),
    );
    Some(v)
}

/// `hand.return_after` from the answer to `0x2484` (f32 seconds; U-6).
pub fn return_after(d: &[u8]) -> Option<Value> {
    Some(rounded(f32_at(d, 0)?, 0.1))
}

/// The group `power_on` from the answers to `0x3884` (lead: 3 own, 0–2 a preset slot; then
/// the pose) and `0x3e84` (the initial-state block: byte 0 the start mode, then the start
/// picture settings, [`start_settings`]).
pub fn power_on(source: &[u8], block: &[u8]) -> Option<Values> {
    let (lead, pose) = presets::parse_pose(source)?;
    if block.len() < 24 {
        return None;
    }
    let mut v = Values::new();
    v.insert(
        "power_on.start.source".into(),
        match lead {
            3 => json!("own"),
            0..=2 => json!(format!("preset_{lead}")),
            other => raw(i64::from(other)),
        },
    );
    v.insert("power_on.start.pose".into(), pose_value(&pose));
    v.insert("power_on.start.mode".into(), named(&START_MODE, block[0]));
    v.extend(start_settings(block));
    Some(v)
}

/// A byte of the block that is "not set" at `ff`, else its name in `table`.
fn unset_or(table: &[(&str, u8)], b: u8) -> Value {
    if b == start::UNSET {
        Value::Null
    } else {
        named(table, b)
    }
}

/// A number byte of the block: `ff` not set, up to `max` the number, else `raw:<n>`.
fn unset_or_number(b: u8, max: u8) -> Value {
    match b {
        start::UNSET => Value::Null,
        n if n <= max => number(f64::from(n)),
        other => raw(i64::from(other)),
    }
}

/// The start picture settings (`power_on.settings.*`, #89) from the initial-state block (at
/// least 24 bytes), each `null` while not set. A value the camera only reads under another
/// byte is `null` without it, as the camera's handler skips it: the focus region needs the
/// continuous focus (byte 2 = 1), the exposure region and compensation the automatic exposure
/// (byte 6 = 1), the temperature the manual white balance (byte 13 = 5).
pub fn start_settings(block: &[u8]) -> Values {
    use start::*;
    let mut v = Values::new();
    let mut put = |path: &str, value: Value| {
        v.insert(path.to_string(), value);
    };
    put(
        "power_on.settings.tracking.profile",
        unset_or(&START_PROFILE, block[PROFILE]),
    );
    put(
        "power_on.settings.focus.mode",
        unset_or(&START_FOCUS, block[FOCUS]),
    );
    put(
        "power_on.settings.focus.region",
        if block[FOCUS] == 1 {
            named(&REGION, block[FOCUS_REGION])
        } else {
            Value::Null
        },
    );
    put(
        "power_on.settings.exposure.mode",
        unset_or(&START_EXPOSURE, block[EXPOSURE]),
    );
    let auto_exposure = block[EXPOSURE] == 1;
    put(
        "power_on.settings.exposure.region",
        if auto_exposure {
            named(&REGION, block[EXPOSURE_REGION])
        } else {
            Value::Null
        },
    );
    put(
        "power_on.settings.exposure.compensation",
        if auto_exposure {
            unset_or_number(block[COMPENSATION], COMPENSATION_MAX)
        } else {
            Value::Null
        },
    );
    put(
        "power_on.settings.image.white_balance.auto",
        match block[WHITE_BALANCE] {
            UNSET => Value::Null,
            WB_AUTO => Value::Bool(true),
            WB_MANUAL => Value::Bool(false),
            other => raw(i64::from(other)),
        },
    );
    put(
        "power_on.settings.image.white_balance.temperature",
        if block[WHITE_BALANCE] == WB_MANUAL {
            let k = u16::from_le_bytes([block[TEMPERATURE], block[TEMPERATURE + 1]]);
            number(f64::from(k))
        } else {
            Value::Null
        },
    );
    for (i, leaf) in START_IMAGE.iter().enumerate() {
        put(leaf, unset_or_number(block[IMAGE + i], IMAGE_MAX));
    }
    v
}

/// One item of `views` from the answers to `0x1504` (name) and `0x1444` (pose) for `id`.
pub fn view(id: u32, name: &[u8], pose: &[u8]) -> Option<Value> {
    let (_, pose) = presets::parse_pose(pose)?;
    Some(json!({
        "id": id,
        "name": presets::parse_view_name(name),
        "pose": pose_value(&pose),
    }))
}

/// The group `presets` from a selector-`0x0c` read (count, then the slots) and the
/// selector-`0x0d` reads that followed it. A list is read only whole: an entry that does not
/// decode, fewer entries than the count, or an entry whose slot the count's list does not name
/// is a failed read (audit: a short list counted as a successful read).
pub fn presets(list: &[u8], entries: &[[u8; 60]]) -> Option<Values> {
    let slots = presets::parse_slots(list);
    if entries.len() != slots.len() {
        return None;
    }
    let mut items = Vec::new();
    for e in entries {
        let p = presets::parse_entry(e)?;
        if !slots.contains(&p.slot) {
            return None;
        }
        items.push(p);
    }
    items.sort_by_key(|p| p.slot);
    let list = items
        .iter()
        .map(|p| json!({"slot": p.slot, "name": p.name, "pose": pose_value(&p.pose)}))
        .collect();
    let mut v = Values::new();
    v.insert("presets".into(), Value::Array(list));
    Some(v)
}

/// The group `on_air` from one sample of the on-air probe.
pub fn on_air(o: &OnAir) -> Values {
    let apps = o
        .apps
        .iter()
        .map(|name| {
            let mut m = Map::new();
            m.insert("name".into(), json!(name));
            Value::Object(m)
        })
        .collect();
    let mut v = Values::new();
    v.insert("on_air.active".into(), Value::Bool(o.active));
    v.insert("on_air.apps".into(), Value::Array(apps));
    v
}

/// The firmware version from the answer to `0x0408` on receiver `0x0d`: a u32 shown as
/// byte 3.2.1.0.
pub fn firmware(d: &[u8]) -> Option<String> {
    let v: [u8; 4] = d.get(..4)?.try_into().ok()?;
    Some(format!("{}.{}.{}.{}", v[3], v[2], v[1], v[0]))
}

/// The serial from the answer to `0x18c8` on receiver `0x0d`: ASCII, trailing NULs dropped.
/// The daemon checks its format (5.5); it is never logged.
pub fn serial(d: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(d).ok()?;
    let text = text.trim_end_matches('\0');
    (!text.is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests;
