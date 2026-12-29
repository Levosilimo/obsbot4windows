use obsbot_proto::description::Description;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavGroup {
    pub id: &'static str,
    pub label: &'static str,
}

pub const NAV_GROUPS: [NavGroup; 4] = [
    NavGroup {
        id: "CAMERA",
        label: "Camera",
    },
    NavGroup {
        id: "TRACKING",
        label: "Tracking",
    },
    NavGroup {
        id: "SETUP",
        label: "Setup",
    },
    NavGroup {
        id: "TOOLS",
        label: "Tools",
    },
];

pub const PINNED_PANELS: [&str; 3] = ["overview", "preview", "diagnostics"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Overview,
    Preview,
    Settings,
    Presets,
    Views,
    Devices,
    Description,
    Diagnostics,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelData {
    pub id: String,
    pub label: String,
    pub help: String,
    pub group: &'static str,
    pub settings: Vec<String>,
    pub actions: Vec<String>,
    pub kind: PanelKind,
}

struct PanelDefinition {
    id: &'static str,
    label: &'static str,
    help: &'static str,
    group: &'static str,
    kind: PanelKind,
    settings: &'static [&'static str],
    prefixes: &'static [&'static str],
    actions: &'static [&'static str],
    action_prefixes: &'static [&'static str],
}

const PANEL_DEFINITIONS: &[PanelDefinition] = &[
    PanelDefinition {
        id: "overview",
        label: "Overview",
        help: "Live camera status, connection state and quick actions.",
        group: "PINNED",
        kind: PanelKind::Overview,
        settings: &["asleep", "on_air.active", "on_air.apps"],
        prefixes: &[],
        actions: &["factory_reset"],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "preview",
        label: "Live Preview",
        help: "Full preview, snapshot, overlay targets and the visual zone and hand area editor.",
        group: "PINNED",
        kind: PanelKind::Preview,
        settings: &[],
        prefixes: &[],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "image",
        label: "Image",
        help: "Picture appearance, white balance and mirroring. All ranges and writability come from the daemon description.",
        group: "CAMERA",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["image."],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "exposure",
        label: "Exposure",
        help: "Exposure mode, metering, shutter and gain. Set exposure mode to manual before editing time or gain.",
        group: "CAMERA",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["exposure."],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "focus",
        label: "Focus",
        help: "Autofocus mode, metering region and manual focus position.",
        group: "CAMERA",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["focus."],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "framing",
        label: "Framing",
        help: "Automatic framing zoom, shot size, speed and framing offsets.",
        group: "CAMERA",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["framing."],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "zoom",
        label: "Zoom",
        help: "Digital zoom factor and field of view, with explicit zoom and stop actions.",
        group: "CAMERA",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["zoom."],
        actions: &["zoom.move", "zoom.stop"],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "tracking",
        label: "Tracking",
        help: "Tracking mode, tracking profile and speed, target feedback and hand gestures.",
        group: "TRACKING",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["tracking.", "gestures."],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "gimbal",
        label: "Gimbal",
        help: "Live gimbal angles, pan direction and move, turn or stop actions.",
        group: "TRACKING",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["gimbal."],
        actions: &[],
        action_prefixes: &["gimbal."],
    },
    PanelDefinition {
        id: "presets",
        label: "Presets",
        help: "Saved preset poses and the preset actions that create, recall, rename, delete or retune their recall mode.",
        group: "TRACKING",
        kind: PanelKind::Presets,
        settings: &["presets"],
        prefixes: &[],
        actions: &[],
        action_prefixes: &["preset."],
    },
    PanelDefinition {
        id: "views",
        label: "Views",
        help: "Saved camera views and the actions that save, recall, rename or delete them.",
        group: "TRACKING",
        kind: PanelKind::Views,
        settings: &["views"],
        prefixes: &[],
        actions: &[],
        action_prefixes: &["view."],
    },
    PanelDefinition {
        id: "zones",
        label: "Zones",
        help: "Tracking zone limits, zone follow behavior and return-pose actions.",
        group: "TRACKING",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["zone."],
        actions: &[],
        action_prefixes: &["zone."],
    },
    PanelDefinition {
        id: "hand",
        label: "Hand",
        help: "Hand gesture tracking, allowed pan/tilt area and hand return-pose actions.",
        group: "TRACKING",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["hand."],
        actions: &[],
        action_prefixes: &["hand."],
    },
    PanelDefinition {
        id: "audio",
        label: "Audio",
        help: "Microphone switch, volume, noise reduction and automatic gain. Toggling the microphone restarts the camera.",
        group: "SETUP",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["audio."],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "led",
        label: "LED",
        help: "Status LED brightness and blink control.",
        group: "SETUP",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["led."],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "usb",
        label: "USB",
        help: "USB identity and product name. Renaming restarts the camera and takes tens of seconds to reappear.",
        group: "SETUP",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["usb."],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "sleep",
        label: "Sleep",
        help: "Automatic sleep, sleep background and wake zoom, with explicit sleep and wake actions.",
        group: "SETUP",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["sleep."],
        actions: &["sleep", "wake"],
        action_prefixes: &["sleep.background."],
    },
    PanelDefinition {
        id: "power_on",
        label: "Power on",
        help: "Power-on tracking mode, initial pose and stored start picture settings, plus the actions that set or apply the power-on pose.",
        group: "SETUP",
        kind: PanelKind::Settings,
        settings: &[],
        prefixes: &["power_on."],
        actions: &[],
        action_prefixes: &["power_on."],
    },
    PanelDefinition {
        id: "devices",
        label: "Devices",
        help: "Devices reported by the daemon, their availability and USB identity.",
        group: "TOOLS",
        kind: PanelKind::Devices,
        settings: &[],
        prefixes: &[],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "description",
        label: "Description",
        help: "The protocol description advertised by the daemon for the selected camera.",
        group: "TOOLS",
        kind: PanelKind::Description,
        settings: &[],
        prefixes: &[],
        actions: &[],
        action_prefixes: &[],
    },
    PanelDefinition {
        id: "diagnostics",
        label: "Diagnostics",
        help: "Connection, revision, pending writes and recent command results.",
        group: "PINNED",
        kind: PanelKind::Diagnostics,
        settings: &[],
        prefixes: &[],
        actions: &[],
        action_prefixes: &[],
    },
];

const SETTING_ORDER: &[&str] = &[
    "asleep",
    "on_air.active",
    "on_air.apps",
    "tracking.mode",
    "tracking.profile",
    "tracking.speed",
    "tracking.target.detected",
    "tracking.target.box",
    "gestures.target_lock",
    "gestures.zoom",
    "gestures.dynamic_zoom",
    "gestures.zoom_ratio",
    "gestures.direction_change",
    "gimbal.pan",
    "gimbal.tilt",
    "gimbal.invert",
    "image.brightness",
    "image.contrast",
    "image.saturation",
    "image.hue",
    "image.sharpness",
    "image.white_balance.auto",
    "image.white_balance.temperature",
    "image.mirror",
    "image.frame_rate",
    "exposure.mode",
    "exposure.region",
    "exposure.compensation",
    "exposure.time",
    "exposure.gain",
    "exposure.hdr",
    "exposure.anti_flicker",
    "focus.mode",
    "focus.region",
    "focus.position",
    "framing.auto_zoom",
    "framing.size",
    "framing.zoom_speed",
    "framing.offset.x",
    "framing.offset.y",
    "framing.part",
    "zoom.factor",
    "zoom.field_of_view",
    "presets",
    "views",
    "zone.enabled",
    "zone.follow",
    "zone.area.pan",
    "zone.area.tilt",
    "zone.return",
    "hand.side",
    "hand.area.pan",
    "hand.area.tilt",
    "hand.return_after",
    "hand.move_gimbal",
    "hand.return",
    "audio.enabled",
    "audio.volume",
    "audio.noise_reduction",
    "audio.auto_gain",
    "audio.in_sleep",
    "led.brightness",
    "led.blink",
    "usb.name",
    "sleep.auto.enabled",
    "sleep.auto.seconds",
    "sleep.background",
    "sleep.background_mirror",
    "sleep.wake_zoom",
    "power_on.mode",
    "power_on.start.source",
    "power_on.start.pose",
    "power_on.start.mode",
    "power_on.settings.tracking.profile",
    "power_on.settings.focus.mode",
    "power_on.settings.focus.region",
    "power_on.settings.exposure.mode",
    "power_on.settings.exposure.region",
    "power_on.settings.exposure.compensation",
    "power_on.settings.image.white_balance.auto",
    "power_on.settings.image.white_balance.temperature",
    "power_on.settings.image.contrast",
    "power_on.settings.image.saturation",
    "power_on.settings.image.sharpness",
    "power_on.settings.image.hue",
];

const ACTION_ORDER: &[&str] = &[
    "gimbal.move",
    "gimbal.stop",
    "gimbal.turn",
    "zoom.move",
    "zoom.stop",
    "preset.save",
    "preset.set_mode",
    "preset.recall",
    "preset.rename",
    "preset.delete",
    "view.save",
    "view.go",
    "view.rename",
    "view.delete",
    "zone.return_here",
    "zone.go_return",
    "hand.return_here",
    "hand.go_return",
    "hand.return_clear",
    "hand.area_reset",
    "power_on.set_pose",
    "power_on.use_current",
    "power_on.use_preset",
    "power_on.go",
    "sleep",
    "wake",
    "sleep.background.upload",
    "sleep.background.download",
    "factory_reset",
];

fn order_key(order: &[&str], value: &str) -> (usize, String) {
    let index = order
        .iter()
        .position(|item| *item == value)
        .unwrap_or(order.len());
    (index, value.to_string())
}

fn matches(settings: &[&str], prefixes: &[&str], value: &str) -> bool {
    settings.contains(&value) || prefixes.iter().any(|prefix| value.starts_with(prefix))
}

fn group_label(segment: &str) -> String {
    let text = segment.replace(['_', '-'], " ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "Other".to_string(),
    }
}

pub fn panel_defs(desc: Option<&Description>) -> Vec<PanelData> {
    let mut panels: Vec<PanelData> = PANEL_DEFINITIONS
        .iter()
        .map(|definition| PanelData {
            id: definition.id.to_string(),
            label: definition.label.to_string(),
            help: definition.help.to_string(),
            group: definition.group,
            settings: Vec::new(),
            actions: Vec::new(),
            kind: definition.kind,
        })
        .collect();
    let Some(desc) = desc else {
        return panels;
    };
    let mut extras: Vec<PanelData> = Vec::new();
    for path in desc.settings.keys() {
        let target = PANEL_DEFINITIONS
            .iter()
            .position(|definition| matches(definition.settings, definition.prefixes, path));
        if let Some(index) = target {
            panels[index].settings.push(path.clone());
        } else {
            let segment = path.split('.').next().unwrap_or(path).to_string();
            let id = format!("extra-{segment}");
            if let Some(extra) = extras.iter_mut().find(|panel| panel.id == id) {
                extra.settings.push(path.clone());
            } else {
                extras.push(PanelData {
                    id,
                    label: group_label(&segment),
                    help: format!("Settings and actions described by the daemon under {segment}."),
                    group: "TOOLS",
                    settings: vec![path.clone()],
                    actions: Vec::new(),
                    kind: PanelKind::Settings,
                });
            }
        }
    }
    for name in desc.actions.keys() {
        let target = PANEL_DEFINITIONS.iter().position(|definition| {
            definition.actions.iter().any(|item| *item == name)
                || definition
                    .action_prefixes
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
        });
        if let Some(index) = target {
            panels[index].actions.push(name.clone());
        } else {
            let segment = name.split('.').next().unwrap_or(name).to_string();
            let id = format!("extra-{segment}");
            if let Some(extra) = extras.iter_mut().find(|panel| panel.id == id) {
                extra.actions.push(name.clone());
            } else {
                extras.push(PanelData {
                    id,
                    label: group_label(&segment),
                    help: format!("Settings and actions described by the daemon under {segment}."),
                    group: "TOOLS",
                    settings: Vec::new(),
                    actions: vec![name.clone()],
                    kind: PanelKind::Settings,
                });
            }
        }
    }
    for panel in &mut panels {
        panel
            .settings
            .sort_by_key(|path| order_key(SETTING_ORDER, path));
        panel
            .actions
            .sort_by_key(|name| order_key(ACTION_ORDER, name));
    }
    for extra in &mut extras {
        extra
            .settings
            .sort_by_key(|path| order_key(SETTING_ORDER, path));
        extra
            .actions
            .sort_by_key(|name| order_key(ACTION_ORDER, name));
    }
    panels.extend(extras);
    panels
}

pub fn section_label(path: &str) -> Option<&'static str> {
    if path.starts_with("power_on.settings.") {
        return Some("Start picture settings at power-on");
    }
    match path.split('.').next() {
        Some("gestures") => Some("Gesture tracking"),
        Some("zone") => Some("Zone tracking"),
        Some("hand") => Some("Hand tracking"),
        Some("tracking") => Some("Tracking"),
        Some("audio") => Some("Microphone"),
        Some("sleep") => Some("Auto-sleep and background"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{PanelKind, panel_defs};
    use obsbot_proto::description::Description;
    use std::collections::BTreeSet;

    #[test]
    fn every_described_setting_and_action_lands_in_exactly_one_panel() {
        let desc: Description = obsbot_device::models::tiny2lite::description::description();
        let panels = panel_defs(Some(&desc));
        let ids: BTreeSet<_> = panels.iter().map(|panel| panel.id.as_str()).collect();
        for id in [
            "overview",
            "preview",
            "image",
            "exposure",
            "focus",
            "framing",
            "zoom",
            "tracking",
            "gimbal",
            "presets",
            "views",
            "zones",
            "hand",
            "audio",
            "led",
            "usb",
            "sleep",
            "power_on",
            "devices",
            "description",
            "diagnostics",
        ] {
            assert!(ids.contains(id), "missing panel {id}");
        }
        let mut setting_count = 0;
        let mut action_count = 0;
        let mut seen_settings = BTreeSet::new();
        let mut seen_actions = BTreeSet::new();
        for panel in &panels {
            setting_count += panel.settings.len();
            action_count += panel.actions.len();
            for path in &panel.settings {
                assert!(seen_settings.insert(path), "duplicate setting {path}");
                assert!(desc.settings.contains_key(path));
            }
            for action in &panel.actions {
                assert!(seen_actions.insert(action), "duplicate action {action}");
                assert!(desc.actions.contains_key(action));
            }
        }
        assert_eq!(setting_count, desc.settings.len());
        assert_eq!(action_count, desc.actions.len());
        assert_eq!(
            panels
                .iter()
                .find(|panel| panel.id == "devices")
                .map(|panel| panel.kind),
            Some(PanelKind::Devices)
        );
    }

    #[test]
    fn unknown_description_segments_get_their_own_panel() {
        let desc: Description = obsbot_device::models::tiny2lite::description::description();
        let mut extra = desc.clone();
        let setting = extra.settings.values().next().unwrap().clone();
        extra.settings.insert("beacon.level".into(), setting);
        let panels = panel_defs(Some(&extra));
        let beacon = panels
            .iter()
            .find(|panel| panel.id == "extra-beacon")
            .expect("extra panel");
        assert_eq!(beacon.settings, vec!["beacon.level".to_string()]);
    }
}
