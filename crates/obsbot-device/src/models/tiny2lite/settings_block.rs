// SPDX-License-Identifier: GPL-3.0-or-later

//! The 40-byte picture settings block shared by the initial-state block (`0x3e84` /
//! `0x3e44`) and a preset's actions block (`0x3d84`): byte layout, defaults, encoding and the
//! dependent-group fill rules.

use crate::contract::camera::Result;
use crate::contract::{CameraError, Ctx};
use crate::family::link::Link;
use crate::models::tiny2lite::model::Memory;
use crate::models::tiny2lite::plan::{FRAMED, TRACKING};
use obsbot_proto::validate::{Fit, check_value};
use obsbot_proto::{Description, Values};
use serde_json::Value;
use std::thread::sleep;
use std::time::Instant;

pub const LEN: usize = 40;

pub mod offset {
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
}

/// "not set" of every group but the exposure compensation.
/// The block offsets and "not set" bytes under their previous `decode::start` paths.
pub mod start {
    pub use super::offset::*;
    pub use super::{COMPENSATION_MAX, IMAGE_MAX, UNSET, UNSET_COMPENSATION, WB_AUTO, WB_MANUAL};
}

pub const UNSET: u8 = 0xff;
/// "not set" of the exposure compensation (byte 8).
pub const UNSET_COMPENSATION: u8 = 0x80;
/// byte 13: the manual white balance (the temperature at bytes 14-15 applies).
pub const WB_MANUAL: u8 = 5;
/// byte 13: the automatic white balance (Inferred, read name only: never measured).
pub const WB_AUTO: u8 = 0;
/// the highest exposure compensation (the live leaf's range, 0..18).
pub const COMPENSATION_MAX: u8 = 18;
/// the highest contrast, saturation, sharpness and hue the handler takes.
pub const IMAGE_MAX: u8 = 100;

/// `focus.region` and `exposure.region` (framed `0x3602`, status 0x0d / short `03 01 <v>`).
pub const REGION: [(&str, u8); 2] = [("global", 0), ("face", 1)];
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
/// The four image leaves of the start picture settings, in block order from [`offset::IMAGE`].
pub const START_IMAGE: [&str; 4] = [
    "power_on.settings.image.contrast",
    "power_on.settings.image.saturation",
    "power_on.settings.image.sharpness",
    "power_on.settings.image.hue",
];

fn wrong(leaf: &str, value: &Value) -> CameraError {
    CameraError::Io(format!("not sent: {value} is no value of {leaf}"))
}

fn int(leaf: &str, v: &Value) -> Result<i32> {
    let x = v.as_f64().ok_or_else(|| wrong(leaf, v))?;
    if x.fract() == 0.0 && x >= f64::from(i32::MIN) && x <= f64::from(i32::MAX) {
        Ok(x as i32)
    } else {
        Err(wrong(leaf, v))
    }
}

fn byte(table: &[(&str, u8)], leaf: &str, v: &Value) -> Result<u8> {
    v.as_str()
        .and_then(|name| table.iter().find(|(n, _)| *n == name).map(|(_, b)| *b))
        .ok_or_else(|| wrong(leaf, v))
}

/// The default 40-byte preset actions block with byte 0 = `mode`: the block the vendor app
/// writes for a preset without picture actions (capture 10).
pub fn preset_base(mode: u8) -> [u8; LEN] {
    let mut b = [UNSET; LEN];
    b[0] = mode;
    b[offset::COMPENSATION] = UNSET_COMPENSATION;
    b[16..20].fill(0);
    b[24] = 0;
    b[33..40].fill(0);
    b
}

/// Applies a patch of `(offset, byte)` pairs to a block; `None` when an offset lies outside.
pub fn patch(block: &mut [u8; LEN], patch: &[(usize, u8)]) -> Option<()> {
    for (at, byte) in patch {
        *block.get_mut(*at)? = *byte;
    }
    Some(())
}

/// The bytes of the initial-state block that a start picture setting (#89) writes: (offset,
/// byte) pairs, only that leaf's own bytes (a mode's write adds the rest of its group,
/// [`whole_group`]). `null` writes the group's "not set": `ff`, and for the exposure group
/// `ff` at byte 6 and `80` at byte 8 (capture 08). The tracking profile has the block's own
/// encoding (sport is 1 there, 2 live), never the live encoder's. The white balance group is
/// only cleared (`null`): a manual one at 5000 K made the camera apply none of the start
/// settings (1.5.0-rc.2 check), so no value of it is written.
pub fn start_setting(leaf: &str, v: &Value) -> Result<Vec<(usize, u8)>> {
    use offset::*;
    let enum_or_unset = |table: &[(&str, u8)], at: usize| -> Result<Vec<(usize, u8)>> {
        if v.is_null() {
            return Ok(vec![(at, UNSET)]);
        }
        Ok(vec![(at, byte(table, leaf, v)?)])
    };
    let small = |max: u8| -> Result<u8> {
        u8::try_from(int(leaf, v)?)
            .ok()
            .filter(|n| *n <= max)
            .ok_or_else(|| wrong(leaf, v))
    };
    match leaf {
        "power_on.settings.tracking.profile" => enum_or_unset(&START_PROFILE, PROFILE),
        "power_on.settings.focus.mode" => enum_or_unset(&START_FOCUS, FOCUS),
        "power_on.settings.focus.region" => Ok(vec![(FOCUS_REGION, byte(&REGION, leaf, v)?)]),
        "power_on.settings.exposure.mode" => {
            if v.is_null() {
                Ok(vec![(EXPOSURE, UNSET), (COMPENSATION, UNSET_COMPENSATION)])
            } else {
                Ok(vec![(EXPOSURE, byte(&START_EXPOSURE, leaf, v)?)])
            }
        }
        "power_on.settings.exposure.region" => Ok(vec![(EXPOSURE_REGION, byte(&REGION, leaf, v)?)]),
        "power_on.settings.exposure.compensation" => {
            Ok(vec![(COMPENSATION, small(COMPENSATION_MAX)?)])
        }
        "power_on.settings.image.white_balance.auto" if v.is_null() => {
            Ok(vec![(WHITE_BALANCE, UNSET)])
        }
        _ => {
            let i = START_IMAGE
                .iter()
                .position(|l| *l == leaf)
                .ok_or_else(|| wrong(leaf, v))?;
            let b = if v.is_null() {
                UNSET
            } else {
                small(IMAGE_MAX)?
            };
            Ok(vec![(IMAGE + i, b)])
        }
    }
}

/// Encodes the white balance group for a preset action: automatic (byte 13 `0`) or manual
/// (byte 13 `5`) with the temperature as u16 little-endian at bytes 14-15.
pub fn white_balance_patch(auto: bool, temperature: Option<u16>) -> Vec<(usize, u8)> {
    if auto {
        return vec![(offset::WHITE_BALANCE, WB_AUTO)];
    }
    let k = temperature.unwrap_or(0);
    vec![
        (offset::WHITE_BALANCE, WB_MANUAL),
        (offset::TEMPERATURE, k as u8),
        (offset::TEMPERATURE + 1, (k >> 8) as u8),
    ]
}

/// A start setting's mode and the leaves of its group that the camera's handler reads only
/// under it, each with the live leaf whose value fills it ([`whole_group`]).
pub const GROUPS: [(&str, &[(&str, &str)]); 2] = [
    (
        "power_on.settings.focus.mode",
        &[("power_on.settings.focus.region", "focus.region")],
    ),
    (
        "power_on.settings.exposure.mode",
        &[
            ("power_on.settings.exposure.region", "exposure.region"),
            (
                "power_on.settings.exposure.compensation",
                "exposure.compensation",
            ),
        ],
    ),
];

/// The bytes a start setting's mode `leaf` = `v` adds to its own `patch` of `block` (the block
/// read by `0x3e84`), so that the stored group is whole: the camera applies a set mode with
/// its dependent bytes as they are, and an exposure group with byte 7 `ff` made it apply
/// region 255 and skip the rest of the block (measured in the 1.5.0-rc.1 check, 2026-12-05).
/// A dependent that already holds a value its leaf can have stays; any other (the group's
/// "not set" included) takes the camera's live value of the matching live leaf, from
/// `live`, the model's last reads, else that leaf's default in `desc`, in the block's
/// encoding ([`start_setting`]). Neither known: refused, the block is not written. A
/// dependent in the same patch comes after its mode (`requires`) and writes its own bytes
/// over the filled ones. A null mode and the other leaves add nothing.
pub fn whole_group(
    desc: &Description,
    live: &Values,
    leaf: &str,
    v: &Value,
    block: &[u8],
    patch: &[(usize, u8)],
) -> Result<Vec<(usize, u8)>> {
    let Some((_, dependents)) = GROUPS.iter().find(|(mode, _)| *mode == leaf) else {
        return Ok(Vec::new());
    };
    if v.is_null() {
        return Ok(Vec::new());
    }
    let mut next = block.to_vec();
    for (at, b) in patch {
        if let Some(x) = next.get_mut(*at) {
            *x = *b;
        }
    }
    if next.len() < offset::IMAGE + START_IMAGE.len() {
        return Err(CameraError::NoAnswer(
            "query 0x3e84: the initial-state block is short".into(),
        ));
    }
    let stored = start_settings(&next);
    let mut fill = Vec::new();
    for (dependent, from) in *dependents {
        let setting = &desc.settings[*dependent];
        let usable = |x: &Value| !x.is_null() && check_value(setting, x, Fit::Write).is_ok();
        if stored.get(*dependent).is_some_and(usable) {
            continue;
        }
        let value = live
            .get(*from)
            .filter(|x| usable(x))
            .or_else(|| desc.settings[*from].default.as_ref().filter(|x| usable(x)))
            .ok_or_else(|| {
                CameraError::Io(format!(
                    "not sent: {leaf} stores its group whole and takes {dependent} from the \
                     camera's {from}, which is not known; set {from} first, in the same patch or in a command of its own"
                ))
            })?;
        fill.extend(start_setting(dependent, value)?);
    }
    Ok(fill)
}

pub fn read_start_block(link: &mut Link, memory: &Memory, ctx: &Ctx) -> Result<Vec<u8>> {
    if let Some(at) = memory.start_written {
        sleep(link.timing().settle_gap.saturating_sub(at.elapsed()));
    }
    link.query(FRAMED, TRACKING, 0x3e84, ctx)
}

pub fn mark_start_written(memory: &mut Memory) {
    memory.start_written = Some(Instant::now());
}

fn unset_or(table: &[(&str, u8)], b: u8) -> Value {
    if b == UNSET {
        Value::Null
    } else {
        table.iter().find(|(_, v)| *v == b).map_or_else(
            || obsbot_proto::values::raw(i64::from(b)),
            |(name, _)| serde_json::json!(name),
        )
    }
}

fn unset_or_number(b: u8, max: u8) -> Value {
    match b {
        UNSET => Value::Null,
        n if n <= max => obsbot_proto::values::number(f64::from(n)),
        other => obsbot_proto::values::raw(i64::from(other)),
    }
}

/// The start picture settings (`power_on.settings.*`, #89) from the initial-state block (at
/// least 24 bytes), each `null` while not set. A value the camera only reads under another
/// byte is `null` without it, as the camera's handler skips it: the focus region needs the
/// continuous focus (byte 2 = 1), the exposure region and compensation the automatic exposure
/// (byte 6 = 1), the temperature the manual white balance (byte 13 = 5).
pub fn start_settings(block: &[u8]) -> Values {
    use offset::*;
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
            let b = block[FOCUS_REGION];
            REGION.iter().find(|(_, v)| *v == b).map_or_else(
                || obsbot_proto::values::raw(i64::from(b)),
                |(name, _)| serde_json::json!(name),
            )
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
            let b = block[EXPOSURE_REGION];
            REGION.iter().find(|(_, v)| *v == b).map_or_else(
                || obsbot_proto::values::raw(i64::from(b)),
                |(name, _)| serde_json::json!(name),
            )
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
            other => obsbot_proto::values::raw(i64::from(other)),
        },
    );
    put(
        "power_on.settings.image.white_balance.temperature",
        if block[WHITE_BALANCE] == WB_MANUAL {
            let k = u16::from_le_bytes([block[TEMPERATURE], block[TEMPERATURE + 1]]);
            obsbot_proto::values::number(f64::from(k))
        } else {
            Value::Null
        },
    );
    for (i, leaf) in START_IMAGE.iter().enumerate() {
        put(leaf, unset_or_number(block[IMAGE + i], IMAGE_MAX));
    }
    v
}
