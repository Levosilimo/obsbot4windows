use crate::binding::{ActionView, FieldView};
use crate::model::State;
use crate::panels::{PanelData, section_label};
use crate::views::panel_fields::value_label;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct FilteredSetting {
    pub path: String,
    pub index: usize,
    pub section: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilteredAction {
    pub name: String,
    pub index: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilteredPanel {
    pub settings: Vec<FilteredSetting>,
    pub actions: Vec<FilteredAction>,
    pub total_settings: usize,
    pub total_actions: usize,
    pub hidden_by_common: usize,
    pub hidden_by_modified: usize,
    pub hidden_by_query: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DirtyEntry {
    pub path: String,
    pub index: usize,
    pub label: String,
    pub draft: String,
}

pub const DEFAULT_COLLAPSED_SECTION: &str = "Start picture settings at power-on";

pub fn section_key(panel_id: &str, label: &str) -> String {
    format!("{panel_id}::{label}")
}

pub fn default_collapsed_sections() -> std::collections::BTreeSet<String> {
    let mut set = std::collections::BTreeSet::new();
    set.insert(section_key("power_on", DEFAULT_COLLAPSED_SECTION));
    set.insert(section_key("presets", "Advanced"));
    set.insert(section_key("views", "Advanced"));
    set
}

pub fn common_paths(panel_id: &str) -> Option<&'static [&'static str]> {
    match panel_id {
        "overview" => Some(&["asleep", "on_air.active", "on_air.apps"]),
        "image" => Some(&[
            "image.brightness",
            "image.contrast",
            "image.saturation",
            "image.sharpness",
            "image.frame_rate",
            "image.mirror",
            "image.white_balance.auto",
        ]),
        "exposure" => Some(&[
            "exposure.mode",
            "exposure.time",
            "exposure.gain",
            "exposure.compensation",
        ]),
        "focus" => Some(&["focus.mode", "focus.position"]),
        "framing" => Some(&["framing.auto_zoom", "framing.size", "framing.part"]),
        "zoom" => Some(&["zoom.factor", "zoom.field_of_view"]),
        "tracking" => Some(&["tracking.mode", "tracking.profile", "tracking.speed"]),
        "gimbal" => Some(&["gimbal.pan", "gimbal.tilt", "gimbal.invert"]),
        "presets" => Some(&["presets"]),
        "views" => Some(&["views"]),
        "zones" => Some(&["zone.enabled", "zone.follow", "zone.return"]),
        "hand" => Some(&["hand.side", "hand.move_gimbal"]),
        "audio" => Some(&["audio.enabled", "audio.volume", "audio.noise_reduction"]),
        "led" => Some(&["led.brightness"]),
        "usb" => Some(&["usb.name"]),
        "sleep" => Some(&["sleep.auto.enabled", "sleep.auto.seconds"]),
        "power_on" => Some(&[
            "power_on.mode",
            "power_on.start.mode",
            "power_on.start.pose",
        ]),
        "devices" | "description" | "diagnostics" => Some(&[]),
        _ => None,
    }
}

pub fn common_actions(panel_id: &str) -> Option<&'static [&'static str]> {
    match panel_id {
        "overview" => Some(&["factory_reset"]),
        "gimbal" => Some(&["gimbal.move", "gimbal.turn", "gimbal.stop"]),
        "zoom" => Some(&["zoom.move", "zoom.stop"]),
        "presets" => Some(&["preset.save", "preset.recall"]),
        "views" => Some(&["view.save", "view.go"]),
        "zones" => Some(&["zone.return_here", "zone.go_return"]),
        "hand" => Some(&["hand.area_reset", "hand.go_return", "hand.return_here"]),
        "sleep" => Some(&["sleep", "wake"]),
        "power_on" => Some(&["power_on.go", "power_on.set_pose", "power_on.use_current"]),
        _ => None,
    }
}

pub fn common_setting(panel: &PanelData, path: &str) -> bool {
    common_paths(&panel.id).is_none_or(|paths| paths.contains(&path))
}

fn common_action(panel: &PanelData, name: &str) -> bool {
    common_actions(&panel.id).is_none_or(|names| names.contains(&name))
}

pub fn setting_help(path: &str) -> &'static str {
    if path.starts_with("power_on.settings.") {
        return "Start picture settings at power-on; the camera restarts when these change.";
    }
    match path {
        "image.brightness" | "image.contrast" | "image.saturation" | "image.hue"
        | "image.sharpness" => "Picture appearance adjustment applied live.",
        "image.frame_rate" => "Video delivery frame rate.",
        "image.mirror" => "Mirror the video image horizontally or vertically.",
        "image.white_balance.auto" | "image.white_balance.temperature" => {
            "White balance control and colour temperature."
        }
        "exposure.mode" => "Automatic, manual or shutter-priority exposure mode.",
        "exposure.time" => "Exposure shutter time in microseconds.",
        "exposure.gain" => "Sensor gain; requires manual exposure.",
        "exposure.compensation" => "Exposure compensation offset.",
        "exposure.anti_flicker" => "Anti-flicker power line frequency.",
        "exposure.hdr" => "High dynamic range video mode.",
        "exposure.region" => "Exposure metering region.",
        "focus.mode" => "Autofocus, continuous or manual focus mode.",
        "focus.position" => "Manual focus position.",
        "focus.region" => "Autofocus metering region.",
        "framing.auto_zoom" => "Automatic framing zoom follows the tracked subject.",
        "framing.size" | "framing.part" => "Framing shot size and framed body part.",
        "framing.offset.x" | "framing.offset.y" => "Framing offset from the subject.",
        "framing.zoom_speed" => "How quickly automatic framing zooms.",
        "zoom.factor" => "Digital zoom factor.",
        "zoom.field_of_view" => "Zoom field of view preset.",
        "tracking.mode" => "Tracking mode: normal, static, hand, group, upper body and more.",
        "tracking.profile" => "Tracking profile such as standard, portrait or sports.",
        "tracking.speed" => "How quickly tracking follows the subject.",
        "tracking.target.detected" | "tracking.target.box" => {
            "Live tracking target detection and target box."
        }
        "gimbal.pan" | "gimbal.tilt" => "Live gimbal angle in degrees.",
        "gimbal.invert" => "Reverse the pan direction.",
        "zone.enabled" => "Zone tracking limits subject movement to an area.",
        "zone.follow" => "Zone tracking follows the target inside the zone.",
        "zone.area.pan" | "zone.area.tilt" => "Tracking zone pan and tilt limits.",
        "zone.return" => "Return pose used by zone tracking.",
        "hand.side" => "Handedness used for hand gesture tracking.",
        "hand.move_gimbal" => "Hand tracking moves the gimbal.",
        "hand.area.pan" | "hand.area.tilt" => "Hand tracking pan and tilt area.",
        "hand.return" | "hand.return_after" => "Hand return pose and timeout.",
        "gestures.dynamic_zoom" | "gestures.zoom" => "Hand gesture zoom controls.",
        "gestures.zoom_ratio" | "gestures.direction_change" => {
            "Hand gesture dynamic zoom ratio and direction."
        }
        "gestures.target_lock" => "Lock the target with a hand gesture.",
        "audio.enabled" => "Microphone switch; toggling restarts the camera.",
        "audio.volume" => "Microphone volume level.",
        "audio.noise_reduction" => "Microphone noise reduction mode.",
        "audio.auto_gain" => "Automatic microphone gain.",
        "audio.in_sleep" => "Keep the microphone active while the camera sleeps.",
        "led.brightness" | "led.blink" => "Status LED brightness and blink.",
        "usb.name" => "USB product name; changing it restarts the camera.",
        "sleep.auto.enabled" | "sleep.auto.seconds" => "Auto-sleep enable and delay.",
        "sleep.background" | "sleep.background_mirror" => "Sleep background image settings.",
        "sleep.wake_zoom" => "Zoom applied when the camera wakes.",
        "power_on.mode" => "Tracking mode at power-on.",
        "power_on.start.mode" | "power_on.start.pose" | "power_on.start.source" => {
            "Initial tracking mode, pose and state source used when the camera starts."
        }
        "asleep" => "Whether the camera is asleep.",
        "on_air.active" | "on_air.apps" => {
            "Whether the camera is streaming and which apps are using it."
        }
        "presets" | "views" => "Saved preset poses and camera views.",
        _ => section_label(path).unwrap_or("Camera setting described by the daemon."),
    }
}

fn normalize(text: &str) -> String {
    text.to_lowercase().replace(['_', '-', '.'], " ")
}

fn query_terms(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(normalize)
        .filter(|term| !term.is_empty())
        .collect()
}

fn contains_all(haystack: &str, terms: &[String]) -> bool {
    let normalized = normalize(haystack);
    terms.iter().all(|term| normalized.contains(term))
}

pub fn field_matches(field: &FieldView, query: &str) -> bool {
    let terms = query_terms(query);
    if terms.is_empty() {
        return true;
    }
    let mut haystack = String::new();
    haystack.push_str(&field.label);
    haystack.push(' ');
    haystack.push_str(&field.path);
    haystack.push(' ');
    haystack.push_str(&field.field_detail());
    haystack.push(' ');
    haystack.push_str(&field.value_text());
    haystack.push(' ');
    haystack.push_str(setting_help(&field.path));
    haystack.push(' ');
    if let Some(unit) = &field.unit {
        haystack.push_str(unit);
        haystack.push(' ');
    }
    for value in field.values.iter().chain(field.writable_values.iter()) {
        haystack.push_str(value);
        haystack.push(' ');
        haystack.push_str(&value_label(value));
        haystack.push(' ');
    }
    for component in &field.components {
        haystack.push_str(&component.label);
        haystack.push(' ');
        haystack.push_str(&component.key);
        haystack.push(' ');
    }
    contains_all(&haystack, &terms)
}

pub fn action_matches(action: &ActionView, query: &str) -> bool {
    let terms = query_terms(query);
    if terms.is_empty() {
        return true;
    }
    let mut haystack = String::new();
    haystack.push_str(&action.label);
    haystack.push(' ');
    haystack.push_str(&action.name);
    haystack.push(' ');
    for warning in &action.warning {
        haystack.push_str(warning);
        haystack.push(' ');
    }
    for (name, param) in &action.params {
        haystack.push_str(&param.label);
        haystack.push(' ');
        haystack.push_str(name);
        haystack.push(' ');
        for value in param.values.iter().chain(param.writable_values.iter()) {
            haystack.push_str(value);
            haystack.push(' ');
            haystack.push_str(&value_label(value));
            haystack.push(' ');
        }
    }
    contains_all(&haystack, &terms)
}

pub fn field_modified(state: &State, path: &str) -> bool {
    if state.field_drafts.contains_key(path) {
        return true;
    }
    if path == "image.brightness" && state.brightness_draft.is_some() {
        return true;
    }
    if path == "exposure.time" && state.exposure_draft.is_some() {
        return true;
    }
    state
        .field(path)
        .is_some_and(|field| field.pending.is_some() || field.unread)
}

pub fn action_modified(state: &State, name: &str) -> bool {
    state
        .action_drafts
        .get(name)
        .is_some_and(|drafts| !drafts.is_empty())
}

pub fn has_active_filters(state: &State) -> bool {
    !state.settings_query.trim().is_empty()
        || !state.settings_scope_all
        || state.settings_modified_only
}

pub fn filter_panel(state: &State, panel: &PanelData) -> FilteredPanel {
    let query = state.settings_query.as_str();
    let has_query = !query.trim().is_empty();
    let mut filtered = FilteredPanel {
        settings: Vec::new(),
        actions: Vec::new(),
        total_settings: panel.settings.len(),
        total_actions: panel.actions.len(),
        hidden_by_common: 0,
        hidden_by_modified: 0,
        hidden_by_query: 0,
    };
    for (index, path) in panel.settings.iter().enumerate() {
        let Some(field) = state.field(path) else {
            continue;
        };
        if has_query && !field_matches(field, query) {
            filtered.hidden_by_query += 1;
            continue;
        }
        if !state.settings_scope_all && !common_setting(panel, path) {
            filtered.hidden_by_common += 1;
            continue;
        }
        if state.settings_modified_only && !field_modified(state, path) {
            filtered.hidden_by_modified += 1;
            continue;
        }
        filtered.settings.push(FilteredSetting {
            path: path.clone(),
            index,
            section: section_label(path),
        });
    }
    for (index, name) in panel.actions.iter().enumerate() {
        let Some(action) = state.action(name) else {
            continue;
        };
        if has_query && !action_matches(action, query) {
            filtered.hidden_by_query += 1;
            continue;
        }
        if !state.settings_scope_all && !common_action(panel, name) {
            filtered.hidden_by_common += 1;
            continue;
        }
        if state.settings_modified_only && !action_modified(state, name) {
            filtered.hidden_by_modified += 1;
            continue;
        }
        filtered.actions.push(FilteredAction {
            name: name.clone(),
            index,
        });
    }
    filtered
}

pub fn filtered_sections(filtered: &FilteredPanel) -> Vec<&'static str> {
    let mut sections: Vec<&'static str> = Vec::new();
    for setting in &filtered.settings {
        let label = setting.section.unwrap_or("Settings");
        if !sections.contains(&label) {
            sections.push(label);
        }
    }
    sections
}

pub fn section_label_at(
    state: &State,
    panel: &PanelData,
    section_index: usize,
) -> Option<&'static str> {
    let filtered = filter_panel(state, panel);
    filtered_sections(&filtered).get(section_index).copied()
}

pub fn collapsed(state: &State, panel_id: &str, section: &str) -> bool {
    if !state.settings_query.trim().is_empty() {
        return false;
    }
    state
        .collapsed_sections
        .contains(&section_key(panel_id, section))
}

pub fn panel_dirty(state: &State, panel: &PanelData) -> Vec<DirtyEntry> {
    let mut entries = Vec::new();
    for (index, path) in panel.settings.iter().enumerate() {
        let draft = if let Some(draft) = state.field_drafts.get(path) {
            Some(crate::binding::format_json_value(draft))
        } else if path == "image.brightness" {
            state.brightness_draft.map(|value| value.to_string())
        } else if path == "exposure.time" {
            state.exposure_draft.map(|value| value.to_string())
        } else {
            None
        };
        let Some(draft) = draft else {
            continue;
        };
        let label = state
            .field(path)
            .map(|field| field.label.clone())
            .unwrap_or_else(|| path.clone());
        entries.push(DirtyEntry {
            path: path.clone(),
            index,
            label,
            draft,
        });
    }
    entries.sort_by_key(|entry| entry.index);
    entries
}

pub fn draft_value(state: &State, path: &str) -> Option<Value> {
    if let Some(value) = state.field_drafts.get(path) {
        return Some(value.clone());
    }
    if path == "image.brightness" {
        return state.brightness_draft.map(Value::from);
    }
    if path == "exposure.time" {
        return state.exposure_draft.map(Value::from);
    }
    None
}
