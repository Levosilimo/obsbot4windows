use crate::error::KsError;
use crate::xu::Xu;
use obsbot_device::contract::camera::Result;
use obsbot_device::contract::{CameraError, ControlRange};

pub const BRIGHTNESS: u32 = 0x0098_0900;
pub const CONTRAST: u32 = 0x0098_0901;
pub const SATURATION: u32 = 0x0098_0902;
pub const HUE: u32 = 0x0098_0903;
pub const WHITE_BALANCE_AUTO: u32 = 0x0098_090c;
pub const GAIN: u32 = 0x0098_0913;
pub const POWER_LINE: u32 = 0x0098_0918;
pub const WHITE_BALANCE_TEMPERATURE: u32 = 0x0098_091a;
pub const SHARPNESS: u32 = 0x0098_091b;
pub const EXPOSURE_COMPENSATION: u32 = 0x0098_091c;
pub const EXPOSURE_MODE: u32 = 0x009a_0901;
pub const EXPOSURE_TIME: u32 = 0x009a_0902;
pub const FOCUS_ABSOLUTE: u32 = 0x009a_090a;
pub const FOCUS_AUTO: u32 = 0x009a_090c;
pub const ZOOM_ABSOLUTE: u32 = 0x009a_090d;

pub const VP_BRIGHTNESS: i32 = 0;
pub const VP_CONTRAST: i32 = 1;
pub const VP_HUE: i32 = 2;
pub const VP_SATURATION: i32 = 3;
pub const VP_SHARPNESS: i32 = 4;
pub const VP_WHITE_BALANCE: i32 = 7;
pub const VP_BACKLIGHT_COMPENSATION: i32 = 8;
pub const VP_GAIN: i32 = 9;
pub const VP_POWERLINE_FREQUENCY: i32 = 13;

pub const CC_ZOOM: i32 = 3;
pub const CC_EXPOSURE: i32 = 4;
pub const CC_FOCUS: i32 = 6;

pub const FLAG_AUTO: u32 = 1;
pub const FLAG_MANUAL: i32 = 2;

pub const EXPOSURE_LOG2_MIN: i32 = -13;
pub const EXPOSURE_LOG2_MAX: i32 = -2;

pub trait StandardControls: Send {
    fn vp_get(&mut self, property: i32) -> std::result::Result<(i32, i32), KsError>;
    fn vp_set(&mut self, property: i32, value: i32, flags: i32)
    -> std::result::Result<(), KsError>;
    fn vp_range(&mut self, property: i32) -> std::result::Result<(i32, i32, i32, i32), KsError>;
    fn cc_get(&mut self, property: i32) -> std::result::Result<(i32, i32), KsError>;
    fn cc_set(&mut self, property: i32, value: i32, flags: i32)
    -> std::result::Result<(), KsError>;
    fn cc_range(&mut self, property: i32) -> std::result::Result<(i32, i32, i32, i32), KsError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    ProcAmp(i32),
    Camera(i32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Value,
    ExposureMode,
    ExposureTime,
    Gain,
    WhiteBalanceAuto,
    WhiteBalanceTemperature,
    FocusAuto,
    FocusPosition,
    PowerLine,
}

pub fn control(id: u32) -> Option<(Control, Kind)> {
    let row = match id {
        BRIGHTNESS => (Control::ProcAmp(VP_BRIGHTNESS), Kind::Value),
        CONTRAST => (Control::ProcAmp(VP_CONTRAST), Kind::Value),
        SATURATION => (Control::ProcAmp(VP_SATURATION), Kind::Value),
        HUE => (Control::ProcAmp(VP_HUE), Kind::Value),
        SHARPNESS => (Control::ProcAmp(VP_SHARPNESS), Kind::Value),
        EXPOSURE_COMPENSATION => (Control::ProcAmp(VP_BACKLIGHT_COMPENSATION), Kind::Value),
        WHITE_BALANCE_AUTO => (Control::ProcAmp(VP_WHITE_BALANCE), Kind::WhiteBalanceAuto),
        GAIN => (Control::ProcAmp(VP_GAIN), Kind::Gain),
        POWER_LINE => (Control::ProcAmp(VP_POWERLINE_FREQUENCY), Kind::PowerLine),
        WHITE_BALANCE_TEMPERATURE => (
            Control::ProcAmp(VP_WHITE_BALANCE),
            Kind::WhiteBalanceTemperature,
        ),
        EXPOSURE_MODE => (Control::Camera(CC_EXPOSURE), Kind::ExposureMode),
        EXPOSURE_TIME => (Control::Camera(CC_EXPOSURE), Kind::ExposureTime),
        FOCUS_ABSOLUTE => (Control::Camera(CC_FOCUS), Kind::FocusPosition),
        FOCUS_AUTO => (Control::Camera(CC_FOCUS), Kind::FocusAuto),
        ZOOM_ABSOLUTE => (Control::Camera(CC_ZOOM), Kind::Value),
        _ => return None,
    };
    Some(row)
}

pub fn exposure_log2_to_units(log2: i32) -> i32 {
    let clamped = log2.clamp(EXPOSURE_LOG2_MIN, EXPOSURE_LOG2_MAX);
    (2_f64.powi(clamped) * 10_000.0).round() as i32
}

pub fn exposure_units_to_log2(units: i32) -> std::result::Result<i32, CameraError> {
    if units <= 0 {
        return Err(CameraError::Rejected(format!(
            "control {EXPOSURE_TIME:#010x}: exposure time {units} is below the 100 us unit"
        )));
    }
    let value = ((f64::from(units)) * 0.0001).log2().round() as i32;
    Ok(value.clamp(EXPOSURE_LOG2_MIN, EXPOSURE_LOG2_MAX))
}

fn rejected(id: u32, value: i32) -> CameraError {
    CameraError::Rejected(format!(
        "control {id:#010x}: {value} is not a value of this control"
    ))
}

fn inactive(id: u32) -> CameraError {
    CameraError::Rejected(format!(
        "control {id:#010x}: the control takes no value while its automatic control is on"
    ))
}

fn is_auto(flags: i32) -> bool {
    (flags as u32) & FLAG_AUTO != 0
}

fn context(id: u32, what: &str, error: KsError) -> CameraError {
    error.into_camera(&format!("UVC control {id:#010x} {what}"))
}

impl<C: Send> Xu<C> {
    fn controls(&mut self) -> Result<&mut (dyn StandardControls + Send + 'static)> {
        self.standard_controls_mut().ok_or_else(|| {
            CameraError::Io("standard UVC controls are not attached to this transport".into())
        })
    }

    fn vp_pair(&mut self, id: u32, property: i32) -> std::result::Result<(i32, i32), CameraError> {
        self.controls()?
            .vp_get(property)
            .map_err(|error| context(id, "GET", error))
    }

    fn cc_pair(&mut self, id: u32, property: i32) -> std::result::Result<(i32, i32), CameraError> {
        self.controls()?
            .cc_get(property)
            .map_err(|error| context(id, "GET", error))
    }

    fn vp_write(
        &mut self,
        id: u32,
        property: i32,
        value: i32,
        flags: i32,
    ) -> std::result::Result<(), CameraError> {
        self.controls()?
            .vp_set(property, value, flags)
            .map_err(|error| context(id, "SET", error))
    }

    fn cc_write(
        &mut self,
        id: u32,
        property: i32,
        value: i32,
        flags: i32,
    ) -> std::result::Result<(), CameraError> {
        self.controls()?
            .cc_set(property, value, flags)
            .map_err(|error| context(id, "SET", error))
    }

    pub fn ctrl_get_mapped(&mut self, id: u32) -> Result<i32> {
        let (control, kind) = control(id).ok_or_else(|| {
            CameraError::Io(format!(
                "standard UVC control {id:#010x} is not mapped on Windows"
            ))
        })?;
        match (control, kind) {
            (Control::ProcAmp(property), Kind::Value | Kind::PowerLine) => {
                Ok(self.vp_pair(id, property)?.0)
            }
            (Control::ProcAmp(property), Kind::WhiteBalanceAuto) => {
                let (_, flags) = self.vp_pair(id, property)?;
                Ok(i32::from(is_auto(flags)))
            }
            (Control::ProcAmp(property), Kind::WhiteBalanceTemperature | Kind::Gain) => {
                Ok(self.vp_pair(id, property)?.0)
            }
            (Control::Camera(property), Kind::Value) => Ok(self.cc_pair(id, property)?.0),
            (Control::Camera(property), Kind::ExposureTime) => {
                let (value, _) = self.cc_pair(id, property)?;
                Ok(exposure_log2_to_units(value))
            }
            (Control::Camera(property), Kind::ExposureMode) => {
                let (_, flags) = self.cc_pair(id, property)?;
                Ok(if is_auto(flags) { 0 } else { 1 })
            }
            (Control::Camera(property), Kind::FocusAuto) => {
                let (_, flags) = self.cc_pair(id, property)?;
                Ok(i32::from(is_auto(flags)))
            }
            (Control::Camera(property), Kind::FocusPosition) => Ok(self.cc_pair(id, property)?.0),
            _ => Err(rejected(id, -1)),
        }
    }

    pub fn ctrl_set_mapped(&mut self, id: u32, value: i32) -> Result<()> {
        let (control, kind) = control(id).ok_or_else(|| {
            CameraError::Io(format!(
                "standard UVC control {id:#010x} is not mapped on Windows"
            ))
        })?;
        match (control, kind) {
            (Control::ProcAmp(property), Kind::Value | Kind::PowerLine) => {
                self.vp_write(id, property, value, FLAG_MANUAL)
            }
            (Control::ProcAmp(property), Kind::WhiteBalanceAuto) => match value {
                0 | 1 => {
                    let (current, _) = self.vp_pair(id, property)?;
                    let flags = if value == 1 {
                        FLAG_AUTO as i32
                    } else {
                        FLAG_MANUAL
                    };
                    self.vp_write(id, property, current, flags)
                }
                other => Err(rejected(id, other)),
            },
            (Control::ProcAmp(property), Kind::WhiteBalanceTemperature) => {
                let (_, flags) = self.vp_pair(WHITE_BALANCE_AUTO, property)?;
                if is_auto(flags) {
                    return Err(inactive(id));
                }
                self.vp_write(id, property, value, FLAG_MANUAL)
            }
            (Control::ProcAmp(property), Kind::Gain) => {
                let (_, flags) = self.cc_pair(EXPOSURE_MODE, CC_EXPOSURE)?;
                if is_auto(flags) {
                    return Err(inactive(id));
                }
                self.vp_write(id, property, value, FLAG_MANUAL)
            }
            (Control::Camera(property), Kind::Value) => {
                self.cc_write(id, property, value, FLAG_MANUAL)
            }
            (Control::Camera(property), Kind::ExposureTime) => {
                let (_, flags) = self.cc_pair(EXPOSURE_MODE, property)?;
                if is_auto(flags) {
                    return Err(inactive(id));
                }
                let log2 = exposure_units_to_log2(value)?;
                self.cc_write(id, property, log2, FLAG_MANUAL)
            }
            (Control::Camera(property), Kind::ExposureMode) => {
                let flags = match value {
                    0 | 3 => FLAG_AUTO as i32,
                    1 => FLAG_MANUAL,
                    other => return Err(rejected(id, other)),
                };
                let (current, _) = self.cc_pair(id, property)?;
                self.cc_write(id, property, current, flags)
            }
            (Control::Camera(property), Kind::FocusAuto) => match value {
                0 | 1 => {
                    let (current, _) = self.cc_pair(id, property)?;
                    let flags = if value == 1 {
                        FLAG_AUTO as i32
                    } else {
                        FLAG_MANUAL
                    };
                    self.cc_write(id, property, current, flags)
                }
                other => Err(rejected(id, other)),
            },
            (Control::Camera(property), Kind::FocusPosition) => {
                let (_, flags) = self.cc_pair(FOCUS_AUTO, property)?;
                if is_auto(flags) {
                    return Err(inactive(id));
                }
                self.cc_write(id, property, value, FLAG_MANUAL)
            }
            _ => Err(rejected(id, value)),
        }
    }

    pub fn ctrl_range_mapped(&mut self, id: u32) -> Result<Option<ControlRange>> {
        let Some((control, kind)) = control(id) else {
            return Ok(None);
        };
        let range = match (control, kind) {
            (Control::ProcAmp(_), Kind::WhiteBalanceAuto) => (0, 1, 1, 1),
            (Control::Camera(_), Kind::ExposureMode) => (0, 1, 1, 0),
            (Control::Camera(_), Kind::FocusAuto) => (0, 1, 1, 1),
            (Control::Camera(property), Kind::ExposureTime) => {
                let raw = self
                    .controls()?
                    .cc_range(property)
                    .map_err(|error| context(id, "GET_RANGE", error))?;
                return Ok(Some(ControlRange {
                    min: exposure_log2_to_units(raw.0),
                    max: exposure_log2_to_units(raw.1),
                    step: 1,
                    default: exposure_log2_to_units(raw.3),
                }));
            }
            (Control::ProcAmp(property), _) => self
                .controls()?
                .vp_range(property)
                .map_err(|error| context(id, "GET_RANGE", error))?,
            (Control::Camera(property), _) => self
                .controls()?
                .cc_range(property)
                .map_err(|error| context(id, "GET_RANGE", error))?,
        };
        Ok(Some(ControlRange {
            min: range.0,
            max: range.1,
            step: range.2,
            default: range.3,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposure_log2_and_units_convert_with_the_measured_rounding() {
        assert_eq!(exposure_log2_to_units(-13), 1);
        assert_eq!(exposure_log2_to_units(-5), 313);
        assert_eq!(exposure_log2_to_units(-4), 625);
        assert_eq!(exposure_log2_to_units(-3), 1250);
        assert_eq!(exposure_log2_to_units(-2), 2500);
        assert_eq!(exposure_log2_to_units(-20), 1);
        assert_eq!(exposure_log2_to_units(0), 2500);
        assert_eq!(exposure_units_to_log2(1), Ok(-13));
        assert_eq!(exposure_units_to_log2(313), Ok(-5));
        assert_eq!(exposure_units_to_log2(625), Ok(-4));
        assert_eq!(exposure_units_to_log2(1250), Ok(-3));
        assert_eq!(exposure_units_to_log2(2500), Ok(-2));
        assert_eq!(exposure_units_to_log2(3000), Ok(-2));
        assert!(matches!(
            exposure_units_to_log2(0),
            Err(CameraError::Rejected(_))
        ));
        assert!(matches!(
            exposure_units_to_log2(-1),
            Err(CameraError::Rejected(_))
        ));
        for log2 in EXPOSURE_LOG2_MIN..=EXPOSURE_LOG2_MAX {
            let units = exposure_log2_to_units(log2);
            assert_eq!(exposure_units_to_log2(units), Ok(log2), "{log2}");
        }
    }

    #[test]
    fn every_mapped_id_has_one_control_and_unknown_ids_are_none() {
        let rows = [
            (BRIGHTNESS, Control::ProcAmp(VP_BRIGHTNESS), Kind::Value),
            (CONTRAST, Control::ProcAmp(VP_CONTRAST), Kind::Value),
            (SATURATION, Control::ProcAmp(VP_SATURATION), Kind::Value),
            (HUE, Control::ProcAmp(VP_HUE), Kind::Value),
            (SHARPNESS, Control::ProcAmp(VP_SHARPNESS), Kind::Value),
            (
                EXPOSURE_COMPENSATION,
                Control::ProcAmp(VP_BACKLIGHT_COMPENSATION),
                Kind::Value,
            ),
            (
                WHITE_BALANCE_AUTO,
                Control::ProcAmp(VP_WHITE_BALANCE),
                Kind::WhiteBalanceAuto,
            ),
            (
                WHITE_BALANCE_TEMPERATURE,
                Control::ProcAmp(VP_WHITE_BALANCE),
                Kind::WhiteBalanceTemperature,
            ),
            (GAIN, Control::ProcAmp(VP_GAIN), Kind::Gain),
            (
                POWER_LINE,
                Control::ProcAmp(VP_POWERLINE_FREQUENCY),
                Kind::PowerLine,
            ),
            (
                EXPOSURE_MODE,
                Control::Camera(CC_EXPOSURE),
                Kind::ExposureMode,
            ),
            (
                EXPOSURE_TIME,
                Control::Camera(CC_EXPOSURE),
                Kind::ExposureTime,
            ),
            (FOCUS_AUTO, Control::Camera(CC_FOCUS), Kind::FocusAuto),
            (
                FOCUS_ABSOLUTE,
                Control::Camera(CC_FOCUS),
                Kind::FocusPosition,
            ),
            (ZOOM_ABSOLUTE, Control::Camera(CC_ZOOM), Kind::Value),
        ];
        for (id, control_value, kind) in rows {
            assert_eq!(control(id), Some((control_value, kind)), "{id:#010x}");
        }
        assert_eq!(control(0), None);
        assert_eq!(control(0x0098_0904), None);
        assert_eq!(control(0x009a_0900), None);
        assert_eq!(control(0x009a_090b), None);
    }
}
