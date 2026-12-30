// SPDX-License-Identifier: GPL-3.0-or-later
// Derived from Tiny4Linux (EUPL-1.2), used under EUPL-1.2 Article 5.

//! Byte builders for the documented commands, plus the setting enums.
//!
//! Short commands go to unit 2 selector 6 (`<cmd> <len> <value>`), framed commands to
//! selector 2 (see [`crate::family::frame`]). Only ids from the protocol reference are used.

use crate::error::{Error, Result};
use crate::family::frame::{FRAME_SIZE, frame};

macro_rules! setting {
    ($(#[$m:meta])* $name:ident { $($v:ident = $n:expr),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($v),+ }
        impl $name {
            /// Every value, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$v),+];
            pub fn from_u8(value: u8) -> Option<Self> {
                match value { $($n => Some(Self::$v),)+ _ => None }
            }
            pub fn to_u8(self) -> u8 {
                match self { $(Self::$v => $n),+ }
            }
        }
    };
}

setting!(FieldOfView { Wide = 0, Medium = 1, Narrow = 2 });
setting!(NoiseReduction { Off = 0, Weak = 1, Medium = 2, Strong = 3 });
setting!(
    /// Vertical tracking type (command 0x0cc4): `headroom` leaves more room above the head.
    /// Only `sport` fixes the tracking gain (1.0) and so overrides `speed-mode`.
    TrackingSpeed { Standard = 0, Headroom = 1, Sport = 2 }
);
setting!(
    /// Fine tracking speed (command 0x0944, query 0x0984): the gain of the pan controller is
    /// 0.25 / 0.5 / 0.75 / 1.0 / 1.25 for the first five; `auto` adapts it. Ignored while the
    /// tracking type is `sport` or the part mode is not `normal`.
    SpeedMode { Lazy = 0, Slow = 1, Normal = 2, Fast = 3, VeryFast = 4, Auto = 5 }
);
setting!(
    /// Size of the auto zoom framing (command 0x0ac4, query 0x0b04). The AI modes upper body and
    /// close-up use `medium_shot` and `medium_close_up`.
    FramingSize {
        LongShot = 0,
        MediumLongShot = 1,
        MediumShot = 2,
        MediumCloseUp = 3,
        CloseUp = 4,
        BigCloseUp = 5,
    }
);
setting!(
    /// How fast the auto zoom follows (command 0x0b44, query 0x0b84).
    AutoZoomSpeed { Slow = 0, Medium = 1, Fast = 2 }
);
setting!(
    /// Which part of the body the framing follows (command 0x1584, query 0x15c4); the AI modes
    /// headless and lower body write the same field.
    PartMode { Normal = 0, HeadRemoval = 1, LowerBody = 2 }
);
setting!(SleepBackground { Black = 0, Image = 1 });
setting!(HandSide { Right = 0, Left = 1 });
setting!(
    /// Autofocus mode of the camera (command 0x3442, query 0x3402): `continuous` keeps refocusing
    /// (status byte 0x0e is 1), `single` focuses once and holds, `manual` takes the position of
    /// `focus set`. Measured on a Tiny 2 Lite: 1 sets byte 0x0e, 2 and 3 clear it.
    AutofocusMode { Continuous = 1, Single = 2, Manual = 3 }
);
setting!(
    /// Automatic exposure mode. The camera reports it only as status byte 0x07 (face).
    /// Manual exposure goes over UVC.
    ExposureMode { Global = 0, Face = 1 }
);

/// AI tracking mode as (mode, sub-mode), the pair of status bytes 0x18 / 0x1c.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiMode {
    Static,
    Normal,
    UpperBody,
    CloseUp,
    Headless,
    LowerBody,
    Desk,
    Whiteboard,
    Hand,
    Group,
}

impl AiMode {
    /// Every mode, in declaration order.
    pub const ALL: &'static [Self] = &[
        Self::Static,
        Self::Normal,
        Self::UpperBody,
        Self::CloseUp,
        Self::Headless,
        Self::LowerBody,
        Self::Desk,
        Self::Whiteboard,
        Self::Hand,
        Self::Group,
    ];

    pub fn to_bytes(self) -> [u8; 2] {
        match self {
            Self::Static => [0, 0],
            Self::Normal => [2, 0],
            Self::UpperBody => [2, 1],
            Self::CloseUp => [2, 2],
            Self::Headless => [2, 3],
            Self::LowerBody => [2, 4],
            Self::Desk => [5, 0],
            Self::Whiteboard => [4, 0],
            Self::Hand => [3, 0],
            Self::Group => [1, 0],
        }
    }

    /// Decodes the mode/sub-mode pair of the status block.
    pub fn from_status(mode: u8, sub: u8) -> Option<Self> {
        match (mode, sub) {
            (0, 0) => Some(Self::Static),
            (2, 0) => Some(Self::Normal),
            (2, 1) => Some(Self::UpperBody),
            (2, 2) => Some(Self::CloseUp),
            (2, 3) => Some(Self::Headless),
            (2, 4) => Some(Self::LowerBody),
            (5, 0) => Some(Self::Desk),
            (4, 0) => Some(Self::Whiteboard),
            (3, 0) => Some(Self::Hand),
            (1, 0) => Some(Self::Group),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    TargetLock,
    Zoom,
    DynamicZoom,
    DirectionChange,
}

impl Gesture {
    /// Every gesture, in declaration order.
    pub const ALL: &'static [Self] = &[
        Self::TargetLock,
        Self::Zoom,
        Self::DynamicZoom,
        Self::DirectionChange,
    ];
}

// Receivers: 0x04 for almost everything, 0x02 for power and exposure.
const TRACKING: u8 = 0x04;
const POWER: u8 = 0x02;

fn invalid(what: &str) -> Error {
    Error::Invalid(what.into())
}

// --- short commands (selector 6) ---

pub fn ai_mode(mode: AiMode) -> [u8; 4] {
    let [m, n] = mode.to_bytes();
    [0x16, 0x02, m, n]
}
pub fn hdr(on: bool) -> [u8; 3] {
    [0x01, 0x01, on as u8]
}
/// Auto-sleep time in seconds; negative turns auto-sleep off (the time is kept).
pub fn auto_sleep(seconds: i16) -> [u8; 4] {
    let [lo, hi] = seconds.to_le_bytes();
    [0x0b, 0x02, lo, hi]
}
pub fn sleep_background(background: SleepBackground) -> [u8; 4] {
    [0x0e, 0x02, 0x00, background.to_u8()]
}
pub fn sleep_background_mirror(on: bool) -> [u8; 4] {
    [0x0e, 0x02, 0x02, on as u8]
}
pub fn led(brightness: u8) -> Result<[u8; 3]> {
    if brightness > 3 {
        return Err(invalid("LED brightness is 0-3"));
    }
    Ok([0x1a, 0x01, brightness])
}
/// Status LED blinking (true) or steady (false). Not part of the status block.
pub fn led_blink(on: bool) -> [u8; 3] {
    [0x18, 0x01, on as u8]
}
/// Zoom after waking up, 0-100 (factor 1 + 3 * percent / 100). The camera keeps 100 for anything
/// above (measured), so this refuses it instead.
pub fn wake_zoom(percent: u8) -> Result<[u8; 4]> {
    if percent > 100 {
        return Err(invalid("wake-up zoom is 0-100 percent"));
    }
    Ok([0x15, 0x02, 0x64, percent])
}
/// The wake-up zoom factor (1.0-4.0) as the 0-100 the camera stores.
pub fn wake_zoom_percent(factor: f32) -> Result<u8> {
    if !(1.0..=4.0).contains(&factor) {
        return Err(invalid("wake-up zoom factor is 1.0-4.0"));
    }
    Ok(((factor - 1.0) * 100.0 / 3.0).round() as u8)
}
/// Work mode the camera starts in: main mode in the high nibble, sub-mode in the low one, the
/// same pair as the AI mode (status byte 0x20). The camera ignores values from 0x60 up.
pub fn default_work_mode(mode: AiMode) -> [u8; 3] {
    let [main, sub] = mode.to_bytes();
    [0x19, 0x01, main << 4 | sub]
}
pub fn field_of_view(fov: FieldOfView) -> [u8; 3] {
    [0x04, 0x01, fov.to_u8()]
}
pub fn mirror(on: bool) -> [u8; 3] {
    [0x14, 0x01, on as u8]
}
pub fn mic_in_sleep(on: bool) -> [u8; 3] {
    [0x13, 0x01, on as u8]
}
pub fn noise_reduction(level: NoiseReduction) -> [u8; 3] {
    [0x0a, 0x01, level.to_u8()]
}
pub fn auto_gain(on: bool) -> [u8; 3] {
    [0x17, 0x01, on as u8]
}
/// Microphone on/off. Every change makes the camera restart (about 18 s).
pub fn microphone(on: bool) -> [u8; 3] {
    [0x1c, 0x01, on as u8]
}
/// The longest USB name the tool writes: 31 characters, the length of the factory name
/// ([`USB_NAME_DEFAULT`]), the longest name written and measured (2026-12-05). The firmware
/// buffer would take 57 (60-byte control, 2 header bytes, one NUL; Inferred), but that was never
/// tried, and a name the camera's USB gadget cannot take may leave the camera unreachable over
/// USB, so the tool stays within what was measured.
pub const USB_NAME_MAX: usize = 31;
/// The USB name the camera has until one is written (measured 2026-12-05).
pub const USB_NAME_DEFAULT: &str = "OBSBOT Tiny 2 Lite StreamCamera";

/// The USB name (the string of the video control interface): `1d <len> <ASCII>` (measured
/// 2026-12-05: `1d 08 "Desk Cam"`). No reply; the camera stores it and restarts (gone after
/// 1–2 s, back after 17–18 s). 1 to [`USB_NAME_MAX`] characters from `A-Z a-z 0-9 space . _ ( ) -`
/// and no space at either end: the camera passes the name to its USB gadget as a quoted kernel
/// module parameter, so `"`, `$`, `\` and the like stay out, and a camera whose gadget does not
/// come up cannot be reached to undo it.
pub fn usb_name(name: &str) -> Result<Vec<u8>> {
    if name.is_empty() || name.len() > USB_NAME_MAX {
        return Err(invalid("a USB name has 1-31 characters"));
    }
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b" ._()-".contains(&b))
    {
        return Err(invalid(
            "a USB name has letters, digits, space and ._()- only",
        ));
    }
    if name.starts_with(' ') || name.ends_with(' ') {
        return Err(invalid("a USB name does not start or end with a space"));
    }
    let mut out = vec![0x1d, name.len() as u8];
    out.extend_from_slice(name.as_bytes());
    Ok(out)
}
/// Second half of the exposure mode: global or face (capture 12: \`03 01 00\` / \`03 01 01\`).
pub fn exposure_mode_select(mode: ExposureMode) -> [u8; 3] {
    [0x03, 0x01, mode.to_u8()]
}

// --- framed commands (selector 2) ---

pub fn tracking_speed(speed: TrackingSpeed, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x0cc4, &[speed.to_u8()], seq)
}
pub fn gesture(gesture: Gesture, on: bool, seq: u16) -> [u8; FRAME_SIZE] {
    let command = match gesture {
        Gesture::TargetLock => 0x30c4,
        Gesture::Zoom => 0x3144,
        Gesture::DynamicZoom => 0x3344,
        Gesture::DirectionChange => 0x33c4,
    };
    frame(TRACKING, command, &[on as u8], seq)
}
pub fn gesture_zoom_ratio(ratio: f32, seq: u16) -> Result<[u8; FRAME_SIZE]> {
    if !(1.0..=4.0).contains(&ratio) {
        return Err(invalid("gesture zoom ratio is 1.0-4.0"));
    }
    Ok(frame(TRACKING, 0x3244, &ratio.to_le_bytes(), seq))
}
pub fn hand_side(side: HandSide, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x2244, &[side.to_u8()], seq)
}
pub fn invert(on: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x3b84, &[on as u8], seq)
}
/// Zone tracking on / off (`0x08c4`). Sent alone, it switched zone tracking both ways on a
/// Tiny 2 Lite (status byte 10 of `0x0104` followed after 1 s and 3 s, measured, #81).
pub fn zone_tracking(on: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x08c4, &[on as u8], seq)
}
/// Gimbal range in obsbot4linux's angles (pan positive = left, tilt positive = up). Measured on a
/// Tiny 2 Lite: pan stops at about ±148, tilt reaches 90. Below -75 the camera goes to sleep
/// (privacy) and parks at -85; on wake it returns to that pose and sleeps again, so -70 is the
/// lowest tilt that is sent.
pub const GIMBAL_PAN_LIMIT: f32 = 150.0;
pub const GIMBAL_TILT_MIN: f32 = -70.0;
pub const GIMBAL_TILT_MAX: f32 = 90.0;
/// Whether pan and tilt (obsbot4linux's angles) are within the gimbal range. Rejects NaN, inf and
/// -1000, which means "keep this axis" in 0x6444.
pub fn gimbal_angles_ok(pan: f32, tilt: f32) -> bool {
    pan.abs() <= GIMBAL_PAN_LIMIT && (GIMBAL_TILT_MIN..=GIMBAL_TILT_MAX).contains(&tilt)
}
/// The four area frames (yaw min / max, pitch min / max), sent one after the other (capture 11).
pub fn zone_area(
    yaw: (f32, f32),
    pitch: (f32, f32),
    seqs: [u16; 4],
) -> Result<[[u8; FRAME_SIZE]; 4]> {
    area(
        "zone area",
        [0x4c04, 0x4c84, 0x4d04, 0x4d84],
        yaw,
        pitch,
        seqs,
    )
}
/// The hand tracking area: the same four values as [`zone_area`] under their own ids
/// (`0x2044`, `0x20c4`, `0x2144`, `0x21c4`; capture 11).
pub fn hand_area(
    yaw: (f32, f32),
    pitch: (f32, f32),
    seqs: [u16; 4],
) -> Result<[[u8; FRAME_SIZE]; 4]> {
    area(
        "hand area",
        [0x2044, 0x20c4, 0x2144, 0x21c4],
        yaw,
        pitch,
        seqs,
    )
}
fn area(
    what: &str,
    ids: [u16; 4],
    yaw: (f32, f32),
    pitch: (f32, f32),
    seqs: [u16; 4],
) -> Result<[[u8; FRAME_SIZE]; 4]> {
    // In the camera's own angles: yaw positive = camera left, pitch positive = down (as 0x6444).
    // The vendor app's areas are yaw -100..100, pitch -30..30 (captures 11, 18); the camera
    // stores more, and zone tracking measured on a Tiny 2 Lite keeps to a tilt of 45 (stopped at
    // 48.7, 90.7 without zone). So the area takes the gimbal range.
    let ok = |(lo, hi): (f32, f32), (min, max): (f32, f32)| {
        lo.is_finite() && hi.is_finite() && lo < hi && lo >= min && hi <= max
    };
    let pitch_range = (-GIMBAL_TILT_MAX, -GIMBAL_TILT_MIN);
    if !ok(yaw, (-GIMBAL_PAN_LIMIT, GIMBAL_PAN_LIMIT)) || !ok(pitch, pitch_range) {
        return Err(invalid(&format!(
            "{what}: min must be below max, pan within -150..150, tilt within -70..90"
        )));
    }
    let values = [yaw.0, yaw.1, pitch.0, pitch.1];
    Ok([0, 1, 2, 3].map(|i| frame(TRACKING, ids[i], &values[i].to_le_bytes(), seqs[i])))
}
/// The frame ids of one axis of an area: the minimum, then the maximum (capture 11).
pub const ZONE_PAN: [u16; 2] = [0x4c04, 0x4c84];
pub const ZONE_PITCH: [u16; 2] = [0x4d04, 0x4d84];
pub const HAND_PAN: [u16; 2] = [0x2044, 0x20c4];
pub const HAND_PITCH: [u16; 2] = [0x2144, 0x21c4];
/// The limits of an area's yaw and pitch (the gimbal range in the camera's angles).
pub const YAW_LIMITS: (f32, f32) = (-GIMBAL_PAN_LIMIT, GIMBAL_PAN_LIMIT);
pub const PITCH_LIMITS: (f32, f32) = (-GIMBAL_TILT_MAX, -GIMBAL_TILT_MIN);

/// One axis of the zone or hand area: its two frames, minimum then maximum (the order for a
/// new range wholly beyond the stored one is U-8). The check and the bytes are those of the
/// axis in [`zone_area`] and [`hand_area`]: finite, minimum below maximum, within `limits`.
pub fn area_axis(
    ids: [u16; 2],
    range: (f32, f32),
    limits: (f32, f32),
    seqs: [u16; 2],
) -> Result<[[u8; FRAME_SIZE]; 2]> {
    let (lo, hi) = range;
    if !(lo.is_finite() && hi.is_finite() && lo < hi && lo >= limits.0 && hi <= limits.1) {
        return Err(invalid(&format!(
            "area: min must be below max and within {}..{}",
            limits.0, limits.1
        )));
    }
    Ok([
        frame(TRACKING, ids[0], &lo.to_le_bytes(), seqs[0]),
        frame(TRACKING, ids[1], &hi.to_le_bytes(), seqs[1]),
    ])
}

/// Sets every bound of the hand tracking area back to the camera's default (-45..45 pan, -30..30
/// tilt): one frame per bound, no data. The reset ids are `0x25c4`, `0x2604`, `0x2644`, `0x2684`.
pub fn hand_area_reset(seqs: [u16; 4]) -> [[u8; FRAME_SIZE]; 4] {
    [0x25c4, 0x2604, 0x2644, 0x2684]
        .into_iter()
        .zip(seqs)
        .map(|(id, seq)| frame(TRACKING, id, &[], seq))
        .collect::<Vec<_>>()
        .try_into()
        .expect("four ids, four seqs")
}
/// Whether the hand tracker may pan (`0x2344`). No caller since PX-U-5 (the camera did not
/// honour it); kept with its byte-guard rows as the carried-over bytes of that frame.
pub fn hand_pan(on: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x2344, &[on as u8], seq)
}
/// Whether the hand tracker may tilt (`0x23c4`).
pub fn hand_tilt(on: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x23c4, &[on as u8], seq)
}
/// Seconds the hand may stay outside the area before the gimbal goes to the return position
/// (`0x2444`, f32).
pub fn hand_return_after(seconds: f32, seq: u16) -> Result<[u8; FRAME_SIZE]> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(invalid("hand return time is 0 seconds or more"));
    }
    Ok(frame(TRACKING, 0x2444, &seconds.to_le_bytes(), seq))
}
/// Whether the hand tracker may move the gimbal at all (`0x26c4`). Not stored by the camera; with
/// 0 it stops the gimbal. The vendor app sends 0 while its hand area dialog is open and 1 on OK
/// (capture 11).
pub fn hand_gimbal(on: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x26c4, &[on as u8], seq)
}
/// Moves the gimbal to the boot pose (the start pose of the initial state). Does not store
/// anything. Short command `00`; a framed command for the same move arms the flag that turns the
/// next zone return into Static (#79), the short command does not. The camera ignores it while
/// asleep or with the gimbal locked.
pub fn startup_go() -> [u8; 3] {
    [0x00, 0x01, 0x01]
}
/// Moves the gimbal to the zone return position (no data).
pub fn zone_return_go(seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x4f44, &[], seq)
}
/// Moves the gimbal to the hand-tracking return position (no data).
pub fn hand_return_go(seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x2584, &[], seq)
}
/// Clears the hand-tracking return position (no data).
pub fn hand_return_reset(seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x2544, &[], seq)
}
/// Autofocus mode: face (true) or global (false). Receiver 2, u32 (capture 12).
pub fn autofocus_mode(face: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(POWER, 0x3602, &(face as u32).to_le_bytes(), seq)
}
/// Microphone volume 0-100 (receiver 2, i16). Status byte 0x22 follows: below 50 near, 50-84
/// standard, from 85 far.
pub fn audio_volume(volume: u8, seq: u16) -> Result<[u8; FRAME_SIZE]> {
    if volume > 100 {
        return Err(invalid("microphone volume is 0-100"));
    }
    Ok(frame(POWER, 0x8102, &i16::from(volume).to_le_bytes(), seq))
}
/// Autofocus mode (receiver 2, u32).
pub fn autofocus_mode_select(mode: AutofocusMode, seq: u16) -> [u8; FRAME_SIZE] {
    frame(POWER, 0x3442, &u32::from(mode.to_u8()).to_le_bytes(), seq)
}
/// Focus once on a point of the picture, x and y in 0..1 from the top left (receiver 2): f32 x,
/// f32 y, u32 action 1, then the search bracket towards infinity and macro, both 100 (the
/// camera's own default window). The camera switches to single autofocus. No caller since
/// PX-U-16 (the picture blurred instead of focusing); kept with its byte-guard rows as the
/// carried-over bytes of that frame. Measured 2026-12-03 (#99): with action word 1 the
/// sharpness of the picture fell from about 440 to 10 at once and the mode read `single`,
/// whatever the brackets; actions 0, 2 and 3 brought a blurred picture back into focus within
/// about 0.6 s. Whether the point decides what is focused is not settled.
pub fn focus_point(x: f32, y: f32, seq: u16) -> Result<[u8; FRAME_SIZE]> {
    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return Err(invalid("focus point x and y are 0.0-1.0"));
    }
    let mut data = Vec::with_capacity(20);
    data.extend_from_slice(&x.to_le_bytes());
    data.extend_from_slice(&y.to_le_bytes());
    for v in [1u32, 100, 100] {
        data.extend_from_slice(&v.to_le_bytes());
    }
    Ok(frame(POWER, 0x3582, &data, seq))
}
/// Zone tracking: automatically follow new targets.
pub fn zone_follow(on: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x4e04, &[on as u8], seq)
}
/// Sleep (true) or wake (false) from the power button.
pub fn sleep(asleep: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(POWER, 0xa0c2, &(asleep as u32).to_le_bytes(), seq)
}
/// Factory reset; the camera restarts and deletes its presets.
pub fn factory_reset(seq: u16) -> [u8; FRAME_SIZE] {
    frame(POWER, 0xa802, &[0x01], seq)
}
/// -1000 on the wire keeps that axis where it is (any value of magnitude 179 or more does).
const KEEP: f32 = -1000.0;

/// The three targets (roll, pitch, yaw) of the pose commands; checked, so that a value the camera
/// would ignore does not report success. Yaw positive turns the camera to its left, pitch
/// positive tilts it down; None keeps that axis.
fn pose_targets(yaw: Option<f32>, pitch: Option<f32>) -> Result<[f32; 3]> {
    if yaw.is_none() && pitch.is_none()
        || !gimbal_angles_ok(yaw.unwrap_or(0.0), pitch.map_or(0.0, |p| -p))
    {
        return Err(invalid(
            "gimbal pose needs pan -150..150 and/or tilt -70..90",
        ));
    }
    Ok([KEEP, pitch.unwrap_or(KEEP), yaw.unwrap_or(KEEP)])
}

fn f32s(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Moves the gimbal with the pose command 0x6444 (joint angles, as fast as the motors go).
/// Degrees; yaw positive turns the camera to its left, pitch positive tilts it down; None keeps
/// that axis.
pub fn gimbal_pose(yaw: Option<f32>, pitch: Option<f32>, seq: u16) -> Result<[u8; FRAME_SIZE]> {
    Ok(frame(
        TRACKING,
        0x6444,
        &f32s(&pose_targets(yaw, pitch)?),
        seq,
    ))
}

/// Slowest and fastest speed of a gimbal move in degrees per second: the gimbal controller caps
/// every axis at 180.
pub const GIMBAL_SPEED_MIN: f32 = 1.0;
pub const GIMBAL_SPEED_MAX: f32 = 180.0;
/// Fastest rate of `gimbal rate`: 0x6484 leaves an axis alone from |v| = 179 up (like the
/// pose commands), so it would report success without turning.
pub const GIMBAL_RATE_MAX: f32 = 178.0;

/// Like [`gimbal_pose`], at `speed` degrees per second (0x6544, joint angles): three speeds, then
/// the three targets.
pub fn gimbal_pose_speed(
    yaw: Option<f32>,
    pitch: Option<f32>,
    speed: f32,
    seq: u16,
) -> Result<[u8; FRAME_SIZE]> {
    if !(GIMBAL_SPEED_MIN..=GIMBAL_SPEED_MAX).contains(&speed) {
        return Err(invalid("gimbal speed is 1-180 degrees per second"));
    }
    let mut data = f32s(&[speed; 3]);
    data.extend(f32s(&pose_targets(yaw, pitch)?));
    Ok(frame(TRACKING, 0x6544, &data, seq))
}

/// Shortest and longest duration of a timed gimbal move in milliseconds (measured 2026-12-03,
/// #80: 100 ms behaves like a plain move).
pub const GIMBAL_TIME_MIN_MS: u32 = 500;
pub const GIMBAL_TIME_MAX_MS: u32 = 10_000;

/// Like [`gimbal_pose`], arriving after `ms` milliseconds (0x65c4, joint angles): three i32
/// times (roll, pitch, yaw), then the three targets. Every moved axis gets the same time and a
/// kept axis gets 0: with different times the slower axis runs past its target and does not stop
/// (measured twice, 2026-12-03, #80). The move takes about 1.2 times `ms`.
pub fn gimbal_pose_time(
    yaw: Option<f32>,
    pitch: Option<f32>,
    ms: u32,
    seq: u16,
) -> Result<[u8; FRAME_SIZE]> {
    if !(GIMBAL_TIME_MIN_MS..=GIMBAL_TIME_MAX_MS).contains(&ms) {
        return Err(invalid("gimbal time is 0.5-10 seconds"));
    }
    let targets = pose_targets(yaw, pitch)?;
    let ms = ms as i32;
    let mut data = Vec::with_capacity(24);
    for t in [0, pitch.map_or(0, |_| ms), yaw.map_or(0, |_| ms)] {
        data.extend(t.to_le_bytes());
    }
    data.extend(f32s(&targets));
    Ok(frame(TRACKING, 0x65c4, &data, seq))
}

/// Turns the gimbal at a speed in degrees per second, like a joystick (0x6484: roll, pitch, yaw).
/// `pan` and `tilt` are obsbot4linux's directions (pan positive = the way `gimbal --pan` turns,
/// tilt positive = up), 0 stops that axis. It keeps turning until a speed of 0 or
/// [`gimbal_stop`]. The camera flips the yaw of this command when exactly one of mirror and
/// invert is on (measured), which is undone here.
pub fn gimbal_rate(
    pan: f32,
    tilt: f32,
    mirror: bool,
    invert: bool,
    seq: u16,
) -> Result<[u8; FRAME_SIZE]> {
    if ![pan, tilt]
        .iter()
        .all(|v| v.is_finite() && v.abs() <= GIMBAL_RATE_MAX)
    {
        return Err(invalid("gimbal rate is -178 to 178 degrees per second"));
    }
    // measured: with mirror and invert off, a positive yaw speed lowers the pose's pan
    let yaw = if mirror != invert { pan } else { -pan } + 0.0;
    Ok(frame(
        TRACKING,
        0x6484,
        &f32s(&[0.0, -tilt + 0.0, yaw]),
        seq,
    ))
}

/// Stops all gimbal axes (0x6704, no data).
pub fn gimbal_stop(seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x6704, &[], seq)
}

/// Zoom to a factor at a speed (0x6884: i32 speed, f32 ratio; the vendor app sends 30, capture
/// 11), the camera clamps the ratio to its range. The speed is the one of the auto zoom (10 slow,
/// 30 medium, 50 fast).
pub fn zoom_to(speed: i32, ratio: f32, seq: u16) -> Result<[u8; FRAME_SIZE]> {
    if !(1.0..=4.0).contains(&ratio) {
        return Err(invalid("zoom factor is 1.0-4.0"));
    }
    if speed < 1 {
        return Err(invalid("zoom speed must be positive"));
    }
    let mut data = speed.to_le_bytes().to_vec();
    data.extend_from_slice(&ratio.to_le_bytes());
    Ok(frame(TRACKING, 0x6884, &data, seq))
}

/// Stops a zoom in progress (0x68c4, no data).
pub fn zoom_stop(seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x68c4, &[], seq)
}

// --- tracking speed and framing (receiver 4, all of them stored in the camera's human tracking
// options; an AI mode change overwrites the ones it also sets) ---

pub fn speed_mode(mode: SpeedMode, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x0944, &[mode.to_u8()], seq)
}
pub fn auto_zoom(on: bool, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x0a44, &[on as u8], seq)
}
pub fn framing_size(size: FramingSize, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x0ac4, &[size.to_u8()], seq)
}
pub fn auto_zoom_speed(speed: AutoZoomSpeed, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x0b44, &[speed.to_u8()], seq)
}
pub fn part_mode(mode: PartMode, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x1584, &[mode.to_u8()], seq)
}
/// The camera clamps the framing offset to this fraction of the frame; a larger value is refused
/// here, so that the read-back is what was asked for.
pub const FRAMING_OFFSET_MAX: f32 = 0.16;
/// Horizontal (0x0bc4) or vertical (0x0c44) framing offset as a fraction of the frame. Which way
/// a positive value moves the framing was not checked.
pub fn framing_offset(vertical: bool, offset: f32, seq: u16) -> Result<[u8; FRAME_SIZE]> {
    if !(-FRAMING_OFFSET_MAX..=FRAMING_OFFSET_MAX).contains(&offset) {
        return Err(invalid("framing offset is -0.16 to 0.16 of the frame"));
    }
    let command = if vertical { 0x0c44 } else { 0x0bc4 };
    Ok(frame(TRACKING, command, &offset.to_le_bytes(), seq))
}
/// Maximum framing zoom (crop ratio), 1.0–4.0.
pub fn framing_max_crop(ratio: f32, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x34c4, &ratio.to_le_bytes(), seq)
}
/// Framing context padding factor, 1.0–3.0.
pub fn framing_context_padding(factor: f32, seq: u16) -> [u8; FRAME_SIZE] {
    frame(TRACKING, 0x3544, &factor.to_le_bytes(), seq)
}
/// Subject reference x or y in the frame, 0.0–1.0.
pub fn framing_reference(vertical: bool, value: f32, seq: u16) -> [u8; FRAME_SIZE] {
    let command = if vertical { 0x3644 } else { 0x35c4 };
    frame(TRACKING, command, &value.to_le_bytes(), seq)
}

#[cfg(test)]
mod tests;
