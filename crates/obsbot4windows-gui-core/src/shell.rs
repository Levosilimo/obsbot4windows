use crate::model::{ConnectionState, State};
use crate::views::label_for_mode;
use obsbot_proto::{Device, State as ProtoState};
use serde_json::{Value, json};

pub const README_LINK: &str = "https://github.com/Levosilimo/obsbot4windows#readme";
pub const LIMITATIONS_LINK: &str =
    "https://github.com/Levosilimo/obsbot4windows/blob/main/README.md#known-limitations";
pub const RELEASES_LINK: &str = "https://github.com/Levosilimo/obsbot4windows/releases";

pub const MIN_WINDOW_WIDTH: f64 = 640.0;
pub const MIN_WINDOW_HEIGHT: f64 = 420.0;
const WINDOW_FRAME_WIDTH: f64 = 32.0;
const WINDOW_FRAME_HEIGHT: f64 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayIconState {
    Disconnected,
    Connected,
    Asleep,
    OnAir,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayChoice {
    pub key: String,
    pub label: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayState {
    pub status: String,
    pub tooltip: String,
    pub connected: bool,
    pub device_id: Option<String>,
    pub asleep: bool,
    pub wake_action: &'static str,
    pub wake_label: &'static str,
    pub action_enabled: bool,
    pub tracking_modes: Vec<TrayChoice>,
    pub presets: Vec<TrayChoice>,
    pub stop_tracking_enabled: bool,
    pub update_available: Option<String>,
    pub update_busy: bool,
    pub icon_state: TrayIconState,
}

pub fn tray_state(state: &State) -> TrayState {
    let connected = state.connection == ConnectionState::Connected;
    let device = state
        .devices
        .iter()
        .find(|device| Some(device.id.as_str()) == state.device_id.as_deref())
        .or(state.device.as_ref());
    let ready = connected && device.is_some() && state.available;
    let error = state.tray_error.as_deref();
    let status = if !connected {
        "Disconnected"
    } else if device.is_none() {
        "No camera"
    } else if !state.available {
        "Unavailable"
    } else if error.is_some() {
        "Error"
    } else if state.asleep {
        "Asleep"
    } else if state.on_air {
        "On air"
    } else {
        "Connected"
    };
    let mut tooltip = match device {
        Some(device) => format!(
            "OBSBot4Windows · {} ({}) · {status}",
            device.name, device.model
        ),
        None => format!("OBSBot4Windows · {status}"),
    };
    if let Some(error) = error {
        tooltip.push_str(&format!(": {error}"));
    }
    let wake_action = if state.asleep { "wake" } else { "sleep" };
    let wake_label = if state.asleep { "Wake" } else { "Sleep" };
    let action_enabled = ready
        && state
            .device
            .as_ref()
            .is_some_and(|device| device.description.actions.contains_key(wake_action));
    let current_mode = state
        .field("tracking.mode")
        .and_then(|field| field.text_value().map(str::to_string))
        .or_else(|| {
            state
                .raw_state
                .as_ref()
                .and_then(|raw| raw.at("tracking.mode"))
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    let tracking_setting =
        device.and_then(|device| device.description.settings.get("tracking.mode"));
    let tracking_modes = if ready && !state.asleep {
        tracking_setting
            .map(|setting| {
                let modes = if setting.writable.is_empty() {
                    &setting.values
                } else {
                    &setting.writable
                };
                modes
                    .iter()
                    .map(|mode| TrayChoice {
                        key: mode.to_string(),
                        label: label_for_mode(mode),
                        active: current_mode.as_deref() == Some(mode.as_str()),
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let tracking_writable = tracking_setting.is_some_and(|setting| {
        !setting.readonly && (!setting.writable.is_empty() || !setting.values.is_empty())
    });
    let stop_tracking_enabled =
        ready && !state.asleep && tracking_writable && current_mode.as_deref() != Some("static");
    let presets = if ready
        && !state.asleep
        && device.is_some_and(|device| device.description.actions.contains_key("preset.recall"))
    {
        preset_choices(state.raw_state.as_ref())
    } else {
        Vec::new()
    };
    let icon_state = if !connected {
        TrayIconState::Disconnected
    } else if error.is_some() {
        TrayIconState::Error
    } else if state.asleep {
        TrayIconState::Asleep
    } else if state.on_air {
        TrayIconState::OnAir
    } else {
        TrayIconState::Connected
    };
    TrayState {
        status: status.into(),
        tooltip,
        connected,
        device_id: device.map(|device| device.id.clone()),
        asleep: state.asleep,
        wake_action,
        wake_label,
        action_enabled,
        tracking_modes,
        presets,
        stop_tracking_enabled,
        update_available: state.update.available_version().map(str::to_string),
        update_busy: state.update.busy(),
        icon_state,
    }
}

fn preset_choices(raw: Option<&ProtoState>) -> Vec<TrayChoice> {
    let Some(list) = raw
        .and_then(|state| state.at("presets"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut items: Vec<(u64, String)> = list
        .iter()
        .filter_map(|item| {
            let object = item.as_object()?;
            let slot = object.get("slot")?.as_u64()?;
            let name = object
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let label = if name.is_empty() {
                format!("Preset {}", slot + 1)
            } else {
                format!("Preset {}: {name}", slot + 1)
            };
            Some((slot, label))
        })
        .collect();
    items.sort_by_key(|item| item.0);
    items
        .into_iter()
        .map(|(slot, label)| TrayChoice {
            key: slot.to_string(),
            label,
            active: false,
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiagnosticsData {
    pub version: String,
    pub log_path: String,
    pub log_tail: String,
    pub report: String,
    pub report_error: Option<String>,
    pub autostart: bool,
    pub readme_url: String,
    pub limitations_url: String,
    pub releases_url: String,
}

impl Default for DiagnosticsData {
    fn default() -> Self {
        Self {
            version: String::new(),
            log_path: String::new(),
            log_tail: String::new(),
            report: String::new(),
            report_error: None,
            autostart: false,
            readme_url: README_LINK.into(),
            limitations_url: LIMITATIONS_LINK.into(),
            releases_url: RELEASES_LINK.into(),
        }
    }
}

impl DiagnosticsData {
    pub fn links(&self) -> [(&str, &str); 3] {
        [
            ("README", self.readme_url.as_str()),
            ("Limitations", self.limitations_url.as_str()),
            ("Releases", self.releases_url.as_str()),
        ]
    }

    pub fn link(&self, index: usize) -> Option<&str> {
        match index {
            0 => Some(&self.readme_url),
            1 => Some(&self.limitations_url),
            2 => Some(&self.releases_url),
            _ => None,
        }
    }

    pub fn allowed_link(url: &str) -> bool {
        matches!(url, README_LINK | LIMITATIONS_LINK | RELEASES_LINK)
    }
}

pub fn sanitized_report(devices: &[Device]) -> String {
    let entries: Vec<Value> = devices
        .iter()
        .map(|device| {
            json!({
                "model": device.model,
                "support": device.support,
                "firmware": device.firmware,
                "video_node_present": device.video_node.is_some(),
                "usb": {
                    "vendor": device.usb.vendor,
                    "product": device.usb.product,
                    "bcd_device": device.usb.bcd_device,
                    "serial_present": device.usb.serial_present,
                    "interfaces": device.usb.interfaces,
                    "extension_units": device.usb.extension_units,
                },
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({ "devices": entries })).unwrap_or_else(|_| "{}".into())
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowPlacement {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

impl Default for WindowPlacement {
    fn default() -> Self {
        Self {
            x: 80.0,
            y: 60.0,
            width: 1180.0,
            height: 820.0,
            maximized: false,
        }
    }
}

impl WindowPlacement {
    pub fn encode(&self) -> String {
        json!({
            "x": self.x,
            "y": self.y,
            "width": self.width,
            "height": self.height,
            "maximized": self.maximized,
        })
        .to_string()
    }

    pub fn decode(text: &str) -> Self {
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            return Self::default();
        };
        let number = |key: &str, fallback: f64| {
            value
                .get(key)
                .and_then(Value::as_f64)
                .filter(|value| value.is_finite())
                .unwrap_or(fallback)
        };
        let default = Self::default();
        Self {
            x: number("x", default.x),
            y: number("y", default.y),
            width: number("width", default.width),
            height: number("height", default.height),
            maximized: value
                .get("maximized")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }

    pub fn clamped(&self, work_origin: (f64, f64), work_size: (f64, f64)) -> Self {
        let max_width = (work_size.0 - WINDOW_FRAME_WIDTH).max(MIN_WINDOW_WIDTH);
        let max_height = (work_size.1 - WINDOW_FRAME_HEIGHT).max(MIN_WINDOW_HEIGHT);
        let width = self.width.clamp(MIN_WINDOW_WIDTH, max_width);
        let height = self.height.clamp(MIN_WINDOW_HEIGHT, max_height);
        let resized = (width - self.width).abs() > 0.5 || (height - self.height).abs() > 0.5;
        let (x, y) = if resized {
            (
                work_origin.0 + (work_size.0 - width - WINDOW_FRAME_WIDTH).max(0.0) * 0.5,
                work_origin.1 + (work_size.1 - height - WINDOW_FRAME_HEIGHT).max(0.0) * 0.5,
            )
        } else {
            (
                self.x.clamp(
                    work_origin.0,
                    (work_origin.0 + work_size.0 - width - WINDOW_FRAME_WIDTH).max(work_origin.0),
                ),
                self.y.clamp(
                    work_origin.1,
                    (work_origin.1 + work_size.1 - height - WINDOW_FRAME_HEIGHT).max(work_origin.1),
                ),
            )
        };
        Self {
            x,
            y,
            width,
            height,
            maximized: self.maximized,
        }
    }
}

pub fn startup_command(executable: &str) -> String {
    format!("\"{executable}\" --minimized")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseStep {
    Hide { first_notice: bool },
    Exit,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CloseLifecycle {
    quitting: bool,
    notice_shown: bool,
}

impl CloseLifecycle {
    pub fn request_close(&mut self) -> CloseStep {
        if self.quitting {
            CloseStep::Exit
        } else {
            let first_notice = !self.notice_shown;
            self.notice_shown = true;
            CloseStep::Hide { first_notice }
        }
    }

    pub fn begin_quit(&mut self) {
        self.quitting = true;
    }

    pub fn is_quitting(&self) -> bool {
        self.quitting
    }

    pub fn notice_shown(&self) -> bool {
        self.notice_shown
    }
}
