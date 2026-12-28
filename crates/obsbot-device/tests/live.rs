// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]

//! Live tests on a connected Tiny 2 Lite (design spec 10.3 track A, 11, 14: camera session
//! CS-1). Every test is `#[ignore]` and does nothing unless `OBSBOT_LIVE=1` is set; the tests
//! that write also need `OBSBOT_LIVE_WRITE=1` and put back what they wrote, also when they fail
//! (a [`Guard`] holds the camera). They talk to the
//! camera only through the model, behind its send-table check, so they send only the model's
//! send table (8.3). Stop `obsbot4linux.socket` and `obsbot4linux.service` first. Run one at a
//! time:
//!
//! `OBSBOT_LIVE=1 cargo test -p obsbot-device --test live -- --ignored --nocapture --test-threads=1`
//!
//! The serial is never printed (4.2): only `short_id` of it.

use obsbot_device::bus::SysfsBus;
use obsbot_device::contract::{Bus, Camera, CameraError, Ctx, Found, Need};
use obsbot_device::family::link::{Link, Timing, process_sequence};
use obsbot_device::models::tiny2lite::description::SETTLE_MS;
use obsbot_device::models::tiny2lite::model::SELECTORS;
use obsbot_device::models::tiny2lite::{act, decode, plan, send_table};
use obsbot_device::transport::checked::Checked;
use obsbot_device::transport::usb::UsbTransport;
use obsbot_proto::validate::{Fit, check_value};
use obsbot_proto::{
    Bound, Description, Params, Setting, SettingType, State, is_valid_serial, short_id, values,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

fn enabled(var: &str) -> bool {
    std::env::var(var).as_deref() == Ok("1")
}

/// The first Tiny 2 Lite the bus finds, opened; `None` (and a line saying why) when the live
/// tests are not enabled or no camera is there.
fn camera(write: bool) -> Option<(Found, Box<dyn Camera>)> {
    if !enabled("OBSBOT_LIVE") || (write && !enabled("OBSBOT_LIVE_WRITE")) {
        eprintln!("skipped: set OBSBOT_LIVE=1 (and OBSBOT_LIVE_WRITE=1 for writes)");
        return None;
    }
    let bus = SysfsBus::new();
    let found = bus
        .scan()
        .into_iter()
        .find(|f| f.model.is_some_and(|m| m.key == "tiny2lite"))
        .expect("a connected Tiny 2 Lite (USB 3564:fef9)");
    let camera = bus.open(&found).expect("open");
    Some((found, camera))
}

/// A raw link to the camera behind the send-table check, for reads the model does not expose.
/// The extension unit is the one with the registry entry's GUID (8.3).
fn link(found: &Found) -> Link {
    let unit = found
        .usb
        .extension_units
        .iter()
        .find(|u| u.guid == plan::XU_GUID)
        .expect("the extension unit of the registry entry")
        .unit;
    let usb_dir = std::path::Path::new("/sys/bus/usb/devices").join(&found.usb.path);
    let t = UsbTransport::new(found.video_node.clone().unwrap(), unit, usb_dir);
    Link::new(
        Box::new(Checked::new(t, send_table::table(), SELECTORS)),
        process_sequence(),
        Timing::CAMERA,
    )
}

/// The group of `leaf` in the model's poll plan.
fn group_of(cam: &dyn Camera, leaf: &str) -> String {
    cam.poll_plan()
        .iter()
        .find(|g| g.leaves.iter().any(|l| l == leaf))
        .unwrap_or_else(|| panic!("{leaf} is in no group"))
        .name
        .clone()
}

/// `leaf` as one read of its group shows it.
fn read_leaf(cam: &mut dyn Camera, leaf: &str) -> Result<Value, CameraError> {
    let group = group_of(cam, leaf);
    Ok(cam.read(&group, &Ctx::none())?[leaf].clone())
}

/// The state after one read of every group, as the daemon publishes it (a group that fails
/// puts its leaves in `unread`): what the checks and the actions see.
fn state(cam: &mut dyn Camera) -> State {
    let mut s = State::new(true);
    for g in cam.poll_plan().to_vec() {
        match cam.read(&g.name, &Ctx::none()) {
            Ok(values) => values.into_iter().for_each(|(leaf, v)| s.set(&leaf, v)),
            Err(_) => s.unread.extend(g.leaves.iter().cloned()),
        }
    }
    s
}

/// `action` as the daemon runs it: the model's check, then the action; the error as text.
fn act(cam: &mut dyn Camera, action: &str, p: Value, st: &State) -> Result<Option<Params>, String> {
    let p = p.as_object().cloned().unwrap_or_default();
    cam.check(action, &p, st).map_err(|r| r.message)?;
    cam.act(action, &p, st, &Ctx::none())
        .map_err(|e| e.to_string())
}

/// The bound, step or default `key` of a setting (`min`, `max`, `step`, `default`).
fn number(s: &Setting, key: &str) -> Option<f64> {
    let b = |b: &Option<Bound>| b.as_ref().and_then(|b| b.get(None));
    match key {
        "min" => b(&s.min),
        "max" => b(&s.max),
        "step" => b(&s.step),
        _ => s.default.as_ref().and_then(Value::as_f64),
    }
}

/// A valid value of a writable leaf next to `before`, from its description: the other bool,
/// another writable enum value, a number one step (or a tenth of its range) up, or down at the
/// top. `None` for the other types (the area ranges are CAM-16's) and for an undecoded value.
fn other_value(s: &Setting, before: &Value) -> Option<Value> {
    match s.kind {
        SettingType::Bool => Some(json!(!before.as_bool()?)),
        SettingType::Enum => s
            .writable
            .iter()
            .find(|w| before.as_str() != Some(w.as_str()))
            .map(|w| json!(w)),
        SettingType::Number => {
            let b = before.as_f64()?;
            let (min, max) = (number(s, "min"), number(s, "max"));
            let step = match (number(s, "step"), min, max) {
                (Some(step), _, _) => step,
                (None, Some(lo), Some(hi)) => (hi - lo) / 10.0,
                _ => 1.0,
            };
            let up = b + step;
            let v = if max.is_none_or(|hi| up <= hi) {
                up
            } else {
                b - step
            };
            Some(match s.precision.as_ref().and_then(|p| p.get(None)) {
                Some(p) => values::rounded(v, p),
                None => values::number(v),
            })
        }
        _ => None,
    }
}

/// Leaves the sweeps leave alone: switching the microphone off can take the USB audio
/// interface away (CAM-8, a step of the session).
const NOT_SWEPT: [&str; 1] = ["audio.enabled"];

/// The writable bool, enum and number leaves with a readback, in the model's apply order.
fn swept(cam: &dyn Camera) -> Vec<String> {
    let desc = cam.description();
    let leaves: Vec<&str> = desc
        .settings
        .iter()
        .filter(|(path, s)| {
            !s.readonly
                && s.readback
                && !NOT_SWEPT.contains(&path.as_str())
                && matches!(
                    s.kind,
                    SettingType::Bool | SettingType::Enum | SettingType::Number
                )
        })
        .map(|(path, _)| path.as_str())
        .collect();
    cam.order(&leaves)
}

/// Puts `leaf` back to `before`. A value that cannot be written (a `raw:<n>` or a `null` read)
/// or a write that fails leaves the leaf as the test wrote it, with a warning.
fn restore(cam: &mut dyn Camera, leaf: &str, before: &Value) {
    let raw = before.as_str().is_some_and(|s| s.starts_with("raw:"));
    let result = if before.is_null() || raw {
        Err(format!("it read {before} before the test"))
    } else {
        cam.apply(leaf, before, &Ctx::none())
            .map_err(|e| e.to_string())
    };
    if let Err(why) = result {
        eprintln!("WARNING: {leaf} not put back: {why}");
    }
}

/// Why `before` cannot be written back to `leaf`, or `None`: a value the camera reports but the
/// model does not write (a start mode stored by the camera's own app) or `raw:<n>`. A test
/// does not write such a leaf, since it could not put the owner's value back.
fn not_restorable(cam: &dyn Camera, leaf: &str, before: &Value) -> Option<String> {
    let s = &cam.description().settings[leaf];
    check_value(s, before, Fit::Write)
        .err()
        .map(|(_, why)| format!("it reads {before}, which cannot be written back ({why})"))
}

/// The leaves a [`Guard`] puts back: every writable leaf with a readback that the sweeps
/// write, and the areas. A leaf with a live topic is left out: its value is the camera's
/// automatic one (writing it back would freeze the automatic control).
fn guarded(cam: &dyn Camera) -> Vec<String> {
    let desc = cam.description();
    let leaves: Vec<&str> = desc
        .settings
        .iter()
        .filter(|(path, s)| {
            !s.readonly
                && s.readback
                && s.live.is_none()
                && !NOT_SWEPT.contains(&path.as_str())
                && matches!(
                    s.kind,
                    SettingType::Bool
                        | SettingType::Enum
                        | SettingType::Number
                        | SettingType::Range
                )
        })
        .map(|(path, _)| path.as_str())
        .collect();
    cam.order(&leaves)
}

/// `leaves` as one read of each of their groups shows them; a group that fails is left out.
fn read_leaves(cam: &mut dyn Camera, leaves: &[String]) -> BTreeMap<String, Value> {
    let mut groups: Vec<String> = leaves.iter().map(|l| group_of(cam, l)).collect();
    groups.sort();
    groups.dedup();
    let mut out = BTreeMap::new();
    for g in groups {
        if let Ok(values) = cam.read(&g, &Ctx::none()) {
            out.extend(values.into_iter().filter(|(l, _)| leaves.contains(l)));
        }
    }
    out
}

/// The leaves of `start` that read differently now, in apply order, each with what it reads
/// (`null` when its group did not read).
fn moved(cam: &mut dyn Camera, start: &BTreeMap<String, Value>) -> Vec<(String, Value)> {
    let leaves: Vec<String> = start.keys().cloned().collect();
    let mut now = read_leaves(cam, &leaves);
    let moved: Vec<&str> = start
        .iter()
        .filter(|(l, v)| !now.get(*l).is_some_and(|n| values::same(n, v)))
        .map(|(l, _)| l.as_str())
        .collect();
    cam.order(&moved)
        .into_iter()
        .map(|l| {
            let v = now.remove(&l).unwrap_or(Value::Null);
            (l, v)
        })
        .collect()
}

/// Writes back every leaf of `start` that reads differently now, in apply order, and waits the
/// settle bound (8.8); returns the leaves it wrote and what they read before.
fn put_back(cam: &mut dyn Camera, start: &BTreeMap<String, Value>) -> Vec<(String, Value)> {
    let moved = moved(cam, start);
    for (leaf, _) in &moved {
        restore(cam, leaf, &start[leaf]);
    }
    if !moved.is_empty() {
        std::thread::sleep(Duration::from_millis(u64::from(SETTLE_MS)));
    }
    moved
}

/// Holds the camera of a writing test and what it read at the start, and puts that back when
/// the test ends, also when an assertion or an `unwrap` panics: it wakes the camera if it was
/// awake at the start and is asleep now, writes back every [`guarded`] leaf that reads differently (in apply order;
/// a second pass for a leaf that a later write moved again, as `zoom.factor` follows
/// `zoom.field_of_view` and an area bound is clamped to the stored other bound, CAM-16) and,
/// when asked, moves the gimbal back. What still differs is printed as a WARNING. A leaf whose
/// `requires` do not hold at the start is not guarded: its value then belongs to the automatic
/// control.
struct Guard {
    cam: Box<dyn Camera>,
    start: BTreeMap<String, Value>,
    awake: bool,
    pose: Option<(f64, f64)>,
}

impl Guard {
    fn new(mut cam: Box<dyn Camera>, pose: bool) -> Guard {
        let leaves = guarded(cam.as_ref());
        let mut start = read_leaves(cam.as_mut(), &leaves);
        let desc = cam.description().clone();
        start.retain(|leaf, _| {
            desc.settings[leaf].requires.iter().all(|r| {
                read_leaf(cam.as_mut(), &r.path).is_ok_and(|v| values::same(&v, &r.equals))
            })
        });
        let awake = read_leaf(cam.as_mut(), "asleep").ok() == Some(json!(false));
        let pose = pose.then(|| read_pose(cam.as_mut())).flatten();
        Guard {
            cam,
            start,
            awake,
            pose,
        }
    }

    fn cam(&mut self) -> &mut dyn Camera {
        self.cam.as_mut()
    }
}

/// The live pose `(pan, tilt)`, when it reads.
fn read_pose(cam: &mut dyn Camera) -> Option<(f64, f64)> {
    let v = cam.read("pose", &Ctx::none()).ok()?;
    Some((v["gimbal.pan"].as_f64()?, v["gimbal.tilt"].as_f64()?))
}

impl Drop for Guard {
    fn drop(&mut self) {
        // nothing here may panic: a panic while a failed test unwinds aborts the run
        let cam = self.cam.as_mut();
        let awake = self.awake;
        let wake = |cam: &mut dyn Camera, why: &str| {
            if awake {
                wake_up(cam, why);
            }
        };
        wake(cam, "putting back");
        for _ in 0..2 {
            if put_back(cam, &self.start).is_empty() {
                break;
            }
        }
        wake(cam, "checking what was put back");
        for (leaf, now) in moved(cam, &self.start) {
            eprintln!(
                "WARNING: {leaf} not put back: it reads {now}, {} at the start; asleep {}",
                self.start[&leaf],
                asleep_text(cam)
            );
        }
        if let Some((pan, tilt)) = self.pose {
            wake(cam, "moving the gimbal back");
            let back = json!({"pan": pan, "tilt": tilt});
            if let Err(e) = act(cam, "gimbal.move", back, &State::new(true)) {
                eprintln!("WARNING: the gimbal not moved back: {e}");
            }
            std::thread::sleep(Duration::from_secs(4));
            match read_pose(cam) {
                Some((p, t)) if (p - pan).abs() <= 1.0 && (t - tilt).abs() <= 1.0 => {}
                now => eprintln!(
                    "WARNING: the gimbal reads {now:?}, not pan {pan} tilt {tilt} as at the \
                     start; asleep {}",
                    asleep_text(cam)
                ),
            }
        }
    }
}

/// `asleep` as the status reads it now, for a FAIL or WARNING line: the camera falls asleep
/// about 10 s after a wake while no video stream is open (CAM-36), and asleep it ignores some
/// writes and turns the gimbal down.
fn asleep_text(cam: &mut dyn Camera) -> String {
    match read_leaf(cam, "asleep") {
        Ok(v) => v.to_string(),
        Err(e) => format!("unread ({e})"),
    }
}

/// Wakes the camera if it is asleep, saying so (`before` names the step), and waits until the
/// status reads awake; a camera that stays asleep is a loud WARNING. Never panics (the guard
/// calls it while a failed test unwinds). Returns whether it was asleep.
fn wake_up(cam: &mut dyn Camera, before: &str) -> bool {
    if read_leaf(cam, "asleep").ok() != Some(json!(true)) {
        return false;
    }
    eprintln!("WARNING: the camera is asleep before {before}: waking it");
    if let Err(e) = act(cam, "wake", json!({}), &State::new(true)) {
        eprintln!("WARNING: the camera did not take `wake`: {e}");
    }
    if until_asleep_is(cam, false).is_none() {
        eprintln!("WARNING: the camera did not wake within 20 s");
    }
    true
}

/// Writes the `requires` values of `s` and returns what those leaves read before.
fn meet(cam: &mut dyn Camera, s: &Setting) -> Vec<(String, Value)> {
    let mut before = Vec::new();
    for r in &s.requires {
        if let Ok(v) = read_leaf(cam, &r.path) {
            before.push((r.path.clone(), v));
        }
        if let Err(e) = cam.apply(&r.path, &r.equals, &Ctx::none()) {
            eprintln!("WARNING: {} = {} not written: {e}", r.path, r.equals);
        }
    }
    before
}

/// The preset in `slot` of a state, when it is listed.
fn preset(st: &State, slot: u64) -> Option<&Value> {
    st.at("presets")?
        .as_array()?
        .iter()
        .find(|p| p.get("slot") == Some(&json!(slot)))
}

/// The lowest preset slot that holds no preset; `None` when all are taken or the list is not
/// read (no preset of the owner is overwritten).
fn free_preset_slot(desc: &Description, st: &State) -> Option<u64> {
    st.at("presets")?;
    let slots = u64::from(*desc.limits.get("presets")?);
    (0..slots).find(|slot| preset(st, *slot).is_none())
}

/// Reads the status group until `asleep` is `want`, every 500 ms for at most 20 s; how long it
/// took.
fn until_asleep_is(cam: &mut dyn Camera, want: bool) -> Option<Duration> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if read_leaf(cam, "asleep").ok() == Some(json!(want)) {
            return Some(start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    None
}

#[path = "live/cases.rs"]
mod cases;
