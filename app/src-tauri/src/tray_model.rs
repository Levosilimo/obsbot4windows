use obsbot_proto::{Device, RevState, State};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct TrayMode {
    pub mode: String,
    pub label: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayPreset {
    pub slot: u64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayView {
    pub status: String,
    pub status_text: String,
    pub tooltip: String,
    pub connected: bool,
    pub device_id: Option<String>,
    pub asleep: bool,
    pub wake_action: &'static str,
    pub wake_label: &'static str,
    pub action_enabled: bool,
    pub tracking_modes: Vec<TrayMode>,
    pub presets: Vec<TrayPreset>,
    pub stop_tracking_enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TrayModel {
    connected: bool,
    devices: Vec<Device>,
    states: BTreeMap<String, State>,
    error: Option<String>,
}

impl TrayModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn connected(&mut self, devices: &[Device], states: &BTreeMap<String, RevState>) {
        self.connected = true;
        self.devices = devices.to_vec();
        self.states = states
            .iter()
            .map(|(id, rev)| (id.clone(), rev.state.clone()))
            .collect();
        self.error = None;
    }

    pub fn devices(&mut self, devices: &[Device]) {
        self.devices = devices.to_vec();
        let ids: Vec<String> = devices.iter().map(|device| device.id.clone()).collect();
        self.states.retain(|id, _| ids.contains(id));
    }

    pub fn state(&mut self, id: &str, state: State) {
        if self.devices.iter().any(|device| device.id == id) {
            self.states.insert(id.to_string(), state);
            self.error = None;
        }
    }

    pub fn disconnected(&mut self, message: &str) {
        self.connected = false;
        self.devices.clear();
        self.states.clear();
        self.error = Some(message.to_string());
    }

    pub fn fail(&mut self, message: impl Into<String>) {
        self.error = Some(message.into());
    }

    pub fn clear_error(&mut self) {
        self.error = None;
    }

    pub fn view(&self) -> TrayView {
        let device = self
            .devices
            .iter()
            .find(|device| device.available && self.states.contains_key(&device.id))
            .or_else(|| {
                self.devices
                    .iter()
                    .find(|device| self.states.contains_key(&device.id))
            })
            .or_else(|| self.devices.first());
        let state = device.and_then(|device| self.states.get(&device.id));
        let available = state.is_some_and(|state| state.available);
        let ready = self.connected && device.is_some() && available;
        let asleep = ready
            && state
                .and_then(|state| state.at("asleep"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
        let on_air = ready
            && state
                .and_then(|state| state.at("on_air.active"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
        let status = if !self.connected {
            "Disconnected"
        } else if device.is_none() {
            "No camera"
        } else if !available {
            "Unavailable"
        } else if self.error.is_some() {
            "Error"
        } else if asleep {
            "Asleep"
        } else if on_air {
            "On air"
        } else {
            "Connected"
        };
        let device_label = device.map(|device| format!("{} ({})", device.name, device.model));
        let mut tooltip = match device_label {
            Some(label) => format!("OBSBot4Windows · {label} · {status}"),
            None => format!("OBSBot4Windows · {status}"),
        };
        if let Some(error) = &self.error {
            tooltip.push_str(&format!(": {error}"));
        }
        let wake_action = if asleep { "wake" } else { "sleep" };
        let wake_label = if asleep { "Wake" } else { "Sleep" };
        let action_enabled = ready
            && device.is_some_and(|device| device.description.actions.contains_key(wake_action));
        let current_mode = state
            .and_then(|state| state.at("tracking.mode"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let tracking_setting =
            device.and_then(|device| device.description.settings.get("tracking.mode"));
        let tracking_modes = if ready && !asleep {
            tracking_setting
                .map(|setting| {
                    let modes = if setting.writable.is_empty() {
                        &setting.values
                    } else {
                        &setting.writable
                    };
                    modes
                        .iter()
                        .map(|mode| TrayMode {
                            label: humanize(mode),
                            active: current_mode.as_deref() == Some(&**mode),
                            mode: mode.to_string(),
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
            ready && !asleep && tracking_writable && current_mode.as_deref() != Some("static");
        let presets = if ready
            && !asleep
            && device.is_some_and(|device| device.description.actions.contains_key("preset.recall"))
        {
            preset_items(state)
        } else {
            Vec::new()
        };
        TrayView {
            status: status.to_string(),
            status_text: format!("Status: {status}"),
            tooltip,
            connected: self.connected,
            device_id: device.map(|device| device.id.clone()),
            asleep,
            wake_action,
            wake_label,
            action_enabled,
            tracking_modes,
            presets,
            stop_tracking_enabled,
        }
    }
}

fn humanize(mode: &str) -> String {
    let text = mode.replace('_', " ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn preset_items(state: Option<&State>) -> Vec<TrayPreset> {
    let list = state
        .and_then(|state| state.at("presets"))
        .and_then(Value::as_array);
    let Some(list) = list else {
        return Vec::new();
    };
    let mut items: Vec<TrayPreset> = list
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
            Some(TrayPreset { slot, label })
        })
        .collect();
    items.sort_by_key(|item| item.slot);
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use obsbot_proto::description::{Action, Asleep, Description, Setting, Support};
    use obsbot_proto::{State, Usb};
    use serde_json::json;

    fn device(id: &str) -> Device {
        let mut settings = BTreeMap::new();
        settings.insert(
            "tracking.mode".to_string(),
            Setting::enumeration("Tracking mode", &["static", "normal", "group", "hand"])
                .writable_only(&["static", "normal", "group"]),
        );
        let mut actions = BTreeMap::new();
        for name in ["wake", "sleep", "preset.recall"] {
            actions.insert(
                name.to_string(),
                Action {
                    label: name.to_string(),
                    params: BTreeMap::new(),
                    result: None,
                    asleep: Asleep::Unknown,
                    requires: Vec::new(),
                    warning: Vec::new(),
                },
            );
        }
        Device {
            id: id.to_string(),
            name: "Tiny 2 Lite".into(),
            model: "tiny2lite".into(),
            support: Support::Tested,
            serial: None,
            firmware: None,
            video_node: None,
            available: true,
            replaced_by: None,
            leased_by: None,
            usb: Usb {
                vendor: "3564".into(),
                product: "fef9".into(),
                product_name: None,
                bcd_device: "0510".into(),
                path: "1-2".into(),
                serial_present: false,
                interfaces: Vec::new(),
                extension_units: Vec::new(),
            },
            description: Description {
                settings,
                actions,
                limits: BTreeMap::new(),
            },
        }
    }

    fn state(asleep: bool, on_air: bool, mode: &str) -> State {
        let mut state = State::new(true);
        state.set("asleep", json!(asleep));
        state.set("on_air", json!({"active": on_air, "apps": []}));
        state.set("tracking.mode", json!(mode));
        state.set(
            "presets",
            json!([
                {"slot": 1, "name": "Desk"},
                {"slot": 0, "name": "", "pose": {"pan": 0.0, "tilt": 0.0, "zoom": 1.0}}
            ]),
        );
        state
    }

    fn rev(state: State) -> RevState {
        RevState { rev: 3, state }
    }

    #[test]
    fn disconnected_view_offers_no_actions() {
        let mut model = TrayModel::new();
        model.disconnected("pipe closed");
        let view = model.view();
        assert_eq!(view.status, "Disconnected");
        assert!(!view.connected);
        assert!(!view.action_enabled);
        assert!(view.tracking_modes.is_empty());
        assert!(view.presets.is_empty());
        assert!(!view.stop_tracking_enabled);
        assert!(view.tooltip.contains("pipe closed"));
    }

    #[test]
    fn asleep_and_on_air_change_status_and_actions() {
        let dev = device("cam-1");
        let mut model = TrayModel::new();
        let states = BTreeMap::from([("cam-1".to_string(), rev(state(true, false, "static")))]);

        model.connected(std::slice::from_ref(&dev), &states);
        let view = model.view();
        assert_eq!(view.status, "Asleep");
        assert_eq!(view.wake_action, "wake");
        assert_eq!(view.wake_label, "Wake");
        assert!(view.action_enabled);
        assert!(view.tracking_modes.is_empty());
        assert!(view.presets.is_empty());

        model.state("cam-1", state(false, true, "normal"));
        let view = model.view();
        assert_eq!(view.status, "On air");
        assert_eq!(view.wake_action, "sleep");
        assert_eq!(view.wake_label, "Sleep");
        assert!(view.action_enabled);
        assert_eq!(view.tracking_modes.len(), 3);
        assert!(
            view.tracking_modes
                .iter()
                .any(|mode| mode.mode == "normal" && mode.active)
        );
        assert_eq!(
            view.presets,
            vec![
                TrayPreset {
                    slot: 0,
                    label: "Preset 1".into()
                },
                TrayPreset {
                    slot: 1,
                    label: "Preset 2: Desk".into()
                }
            ]
        );
        assert!(view.stop_tracking_enabled);
    }

    #[test]
    fn no_mode_or_preset_actions_when_static_or_empty() {
        let dev = device("cam-1");
        let mut model = TrayModel::new();
        let mut empty = state(false, false, "static");
        empty.set("presets", json!([]));
        let states = BTreeMap::from([("cam-1".to_string(), rev(empty))]);
        model.connected(&[dev], &states);
        let view = model.view();
        assert!(view.presets.is_empty());
        assert!(!view.stop_tracking_enabled);
    }

    #[test]
    fn device_updates_drop_stale_states_and_errors_clear() {
        let dev = device("cam-1");
        let mut model = TrayModel::new();
        let states = BTreeMap::from([("cam-1".to_string(), rev(state(false, false, "normal")))]);
        model.connected(std::slice::from_ref(&dev), &states);
        model.fail("temporary failure");
        assert_eq!(model.view().status, "Error");
        model.clear_error();
        assert_eq!(model.view().status, "Connected");
        model.devices(&[dev]);
        assert_eq!(model.view().tracking_modes.len(), 3);
        model.devices(&[]);
        let view = model.view();
        assert_eq!(view.status, "No camera");
        assert!(view.tracking_modes.is_empty());
        assert!(view.device_id.is_none());
    }

    #[test]
    fn action_failure_marks_the_status_as_error_until_the_next_state() {
        let dev = device("cam-1");
        let mut model = TrayModel::new();
        let states = BTreeMap::from([("cam-1".to_string(), rev(state(false, false, "normal")))]);
        model.connected(&[dev], &states);
        model.fail("camera refused wake");
        let view = model.view();
        assert_eq!(view.status, "Error");
        assert!(view.tooltip.contains("camera refused wake"));
        model.state("cam-1", state(false, false, "normal"));
        assert_eq!(model.view().status, "Connected");
    }
}
