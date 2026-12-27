export interface PanelDef {
  id: string;
  label: string;
  help: string;
  prefixes: string[];
  settings: string[];
  actions: string[];
  quickSettings?: Array<{ path: string; label: string }>;
  quickActions?: string[];
}

export const SETTING_LABELS: Record<string, string> = {
  asleep: "Camera asleep",
  "on_air.active": "On air",
  "on_air.apps": "Applications using the camera",
  "gimbal.pan": "Pan",
  "gimbal.tilt": "Tilt",
  "gimbal.invert": "Reverse pan direction",
  "zoom.factor": "Zoom factor",
  "zoom.field_of_view": "Field of view",
  "tracking.mode": "Tracking mode",
  "tracking.profile": "Tracking profile",
  "tracking.speed": "Tracking speed",
  "tracking.target.detected": "Target detected",
  "tracking.target.box": "Target box",
  "framing.auto_zoom": "Automatic framing zoom",
  "framing.size": "Framing size",
  "framing.zoom_speed": "Framing zoom speed",
  "framing.offset.x": "Horizontal framing offset",
  "framing.offset.y": "Vertical framing offset",
  "framing.part": "Framed part",
  "gestures.target_lock": "Gesture target lock",
  "gestures.zoom": "Gesture zoom",
  "gestures.zoom_ratio": "Gesture zoom ratio",
  "gestures.dynamic_zoom": "Gesture dynamic zoom",
  "gestures.direction_change": "Reverse dynamic zoom gesture",
  "zone.enabled": "Zone tracking",
  "zone.follow": "Zone follow target",
  "zone.area.pan": "Zone pan range",
  "zone.area.tilt": "Zone tilt range",
  "zone.return": "Zone return pose",
  "hand.side": "Handedness",
  "hand.area.pan": "Hand pan range",
  "hand.area.tilt": "Hand tilt range",
  "hand.return_after": "Hand return delay",
  "hand.move_gimbal": "Hand tracking moves gimbal",
  "hand.return": "Hand return pose",
  presets: "Saved presets",
  views: "Saved views",
  "exposure.mode": "Exposure mode",
  "exposure.region": "Exposure metering region",
  "exposure.time": "Exposure time",
  "exposure.gain": "Exposure gain",
  "exposure.compensation": "Exposure compensation",
  "exposure.hdr": "High dynamic range",
  "exposure.anti_flicker": "Anti-flicker",
  "image.brightness": "Brightness",
  "image.contrast": "Contrast",
  "image.saturation": "Saturation",
  "image.hue": "Hue",
  "image.sharpness": "Sharpness",
  "image.white_balance.auto": "Automatic white balance",
  "image.white_balance.temperature": "White balance temperature",
  "image.mirror": "Mirror image",
  "image.frame_rate": "Frame rate",
  "focus.mode": "Focus mode",
  "focus.region": "Focus region",
  "focus.position": "Manual focus position",
  "audio.enabled": "Microphone",
  "usb.name": "USB product name",
  "audio.volume": "Microphone volume",
  "audio.noise_reduction": "Noise reduction",
  "audio.auto_gain": "Automatic microphone gain",
  "audio.in_sleep": "Microphone while asleep",
  "led.brightness": "LED brightness",
  "led.blink": "LED blink",
  "sleep.auto.enabled": "Automatic sleep",
  "sleep.auto.seconds": "Auto-sleep delay",
  "sleep.background": "Sleep background",
  "sleep.background_mirror": "Mirror sleep background",
  "sleep.wake_zoom": "Zoom on wake",
  "power_on.mode": "Tracking mode at power-on",
  "power_on.start.source": "Initial state source",
  "power_on.start.pose": "Initial pose",
  "power_on.start.mode": "Initial tracking mode",
  "power_on.settings.tracking.profile": "Power-on tracking profile",
  "power_on.settings.focus.mode": "Power-on focus mode",
  "power_on.settings.focus.region": "Power-on focus region",
  "power_on.settings.exposure.mode": "Power-on exposure mode",
  "power_on.settings.exposure.region": "Power-on exposure region",
  "power_on.settings.exposure.compensation": "Power-on exposure compensation",
  "power_on.settings.image.white_balance.auto": "Power-on automatic white balance",
  "power_on.settings.image.white_balance.temperature": "Power-on white balance temperature",
  "power_on.settings.image.contrast": "Power-on contrast",
  "power_on.settings.image.saturation": "Power-on saturation",
  "power_on.settings.image.sharpness": "Power-on sharpness",
  "power_on.settings.image.hue": "Power-on hue",
};

export const SETTING_HELP: Record<string, string> = {
  asleep: "True while the camera is in sleep mode. Wake it before changing settings that are ignored while asleep.",
  "on_air.active": "True while an application is streaming from the camera; the daemon polls this status.",
  "on_air.apps": "Applications currently using the camera, excluding the daemon itself.",
  "gimbal.pan": "Live pan angle in degrees, updated by the pose live topic.",
  "gimbal.tilt": "Live tilt angle in degrees, updated by the pose live topic.",
  "gimbal.invert": "Reverse the direction of pan motion when tracking or moving the gimbal.",
  "zoom.factor": "Digital zoom factor from 1x (wide) to 4x. The camera may take a moment to settle.",
  "zoom.field_of_view": "Select the wide, medium or narrow field of view. This is ignored while the camera sleeps.",
  "tracking.mode": "Choose how the camera tracks people or subjects; static stops tracking and holds the current pose.",
  "tracking.profile": "Tune tracking behavior for standard scenes, headroom framing or fast sport motion.",
  "tracking.speed": "How quickly tracking follows a target. Auto lets the camera choose.",
  "tracking.target.detected": "True when the camera currently sees a tracking target.",
  "tracking.target.box": "Normalized bounding box of the current target, updated by the target live topic.",
  "framing.auto_zoom": "Let automatic framing adjust the zoom to keep the subject well framed.",
  "framing.size": "Preferred shot size used by automatic framing.",
  "framing.zoom_speed": "Speed at which automatic framing changes zoom.",
  "framing.offset.x": "Shift the framing window horizontally as a fraction of the frame.",
  "framing.offset.y": "Shift the framing window vertically as a fraction of the frame.",
  "framing.part": "Choose whether framing follows the head, removes the head area, or includes the lower body.",
  "gestures.target_lock": "Toggle target lock with a hand gesture.",
  "gestures.zoom": "Toggle zoom gestures.",
  "gestures.zoom_ratio": "Zoom ratio applied when a zoom gesture triggers.",
  "gestures.dynamic_zoom": "Enable dynamic zoom gestures.",
  "gestures.direction_change": "Reverse the direction of the dynamic zoom gesture.",
  "zone.enabled": "Restrict tracking to a configurable pan and tilt zone.",
  "zone.follow": "Keep following a target inside the tracking zone.",
  "zone.area.pan": "Minimum and maximum pan angles in degrees for zone tracking.",
  "zone.area.tilt": "Minimum and maximum tilt angles in degrees for zone tracking.",
  "zone.return": "Pose the camera returns to when leaving the zone; set it with the zone action.",
  "hand.side": "Select which hand is used for hand gestures.",
  "hand.area.pan": "Minimum and maximum pan angles in degrees for hand tracking.",
  "hand.area.tilt": "Minimum and maximum tilt angles in degrees for hand tracking.",
  "hand.return_after": "Seconds of inactivity before hand tracking returns the camera.",
  "hand.move_gimbal": "Allow hand tracking to move the gimbal; this leaf has no readback.",
  "hand.return": "Pose used when hand tracking returns; null when not set.",
  presets: "Read-only list of saved presets; create, recall, rename, delete or set their mode with preset actions.",
  views: "Read-only list of saved views; create, go to, rename or delete them with view actions.",
  "exposure.mode": "Auto exposure or manual exposure; manual unlocks exposure time and gain.",
  "exposure.region": "Meter exposure on the detected face or across the whole frame.",
  "exposure.time": "Shutter time in microseconds (100 us steps); available only in manual exposure mode.",
  "exposure.gain": "Sensor gain from 1 to 64; available only in manual exposure mode.",
  "exposure.compensation": "Exposure compensation from 0 to 18 in automatic exposure mode.",
  "exposure.hdr": "Enable high dynamic range exposure.",
  "exposure.anti_flicker": "Match exposure flicker compensation to the local mains frequency.",
  "image.brightness": "Picture brightness from 0 to 100.",
  "image.contrast": "Picture contrast from 0 to 100.",
  "image.saturation": "Picture color saturation from 0 to 100.",
  "image.hue": "Picture hue shift from 0 to 100.",
  "image.sharpness": "Picture sharpness from 0 to 100.",
  "image.white_balance.auto": "Let the camera choose white balance automatically.",
  "image.white_balance.temperature": "White balance color temperature in kelvin; available only when auto white balance is off.",
  "image.mirror": "Mirror the camera image horizontally.",
  "image.frame_rate": "Read-only frame rate status reported by the camera.",
  "focus.mode": "Continuous autofocus, single autofocus or manual focus.",
  "focus.region": "Focus on the detected face or across the whole frame.",
  "focus.position": "Manual lens focus position from 0 to 100; available only in manual focus mode.",
  "audio.enabled": "Enable or disable the microphone. Changing this restarts the camera.",
  "usb.name": "USB product name shown by the camera, 1-31 printable ASCII characters. Every write restarts the camera.",
  "audio.volume": "Microphone input volume from 0 to 100 percent.",
  "audio.noise_reduction": "Microphone noise reduction strength.",
  "audio.auto_gain": "Let the microphone adjust its input gain automatically.",
  "audio.in_sleep": "Keep the microphone enabled while the camera is asleep.",
  "led.brightness": "Camera LED brightness from 0 (off) to 3.",
  "led.blink": "Blink the LED; ignored while asleep and has no readback.",
  "sleep.auto.enabled": "Put the camera to sleep after the configured idle delay.",
  "sleep.auto.seconds": "Seconds of inactivity before automatic sleep.",
  "sleep.background": "What the camera displays while asleep: black or a background image.",
  "sleep.background_mirror": "Mirror the sleep background image.",
  "sleep.wake_zoom": "Zoom applied when the camera wakes.",
  "power_on.mode": "Tracking mode selected when the camera powers on.",
  "power_on.start.source": "Read-only source of the power-on pose: own pose or a preset.",
  "power_on.start.pose": "Read-only pose the camera returns to at power-on.",
  "power_on.start.mode": "Initial tracking mode applied at power-on.",
  "power_on.settings.tracking.profile": "Tracking profile stored in the power-on start picture settings; null keeps the live value.",
  "power_on.settings.focus.mode": "Focus mode stored for power-on; null clears the stored value.",
  "power_on.settings.focus.region": "Focus region stored for power-on when focus mode is continuous; null keeps the live value.",
  "power_on.settings.exposure.mode": "Exposure mode stored for power-on; null clears the stored value.",
  "power_on.settings.exposure.region": "Exposure region stored for power-on in auto exposure; null keeps the live value.",
  "power_on.settings.exposure.compensation": "Exposure compensation stored for power-on in auto exposure; null keeps the live value.",
  "power_on.settings.image.white_balance.auto": "Power-on automatic white balance can only be cleared with null.",
  "power_on.settings.image.white_balance.temperature": "Read-only stored white balance temperature reported from the power-on block.",
  "power_on.settings.image.contrast": "Contrast stored for power-on; null keeps the live value.",
  "power_on.settings.image.saturation": "Saturation stored for power-on; null keeps the live value.",
  "power_on.settings.image.sharpness": "Sharpness stored for power-on; null keeps the live value.",
  "power_on.settings.image.hue": "Hue stored for power-on; null keeps the live value.",
};

export const ACTION_LABELS: Record<string, string> = {
  "gimbal.move": "Move gimbal to a pose",
  "gimbal.stop": "Stop gimbal",
  "gimbal.turn": "Start continuous gimbal turn",
  "zoom.move": "Zoom to a factor",
  "zoom.stop": "Stop zooming",
  "preset.save": "Save preset",
  "preset.set_mode": "Set preset recall mode",
  "preset.recall": "Recall preset",
  "preset.rename": "Rename preset",
  "preset.delete": "Delete preset",
  "view.save": "Save view",
  "view.go": "Go to view",
  "view.rename": "Rename view",
  "view.delete": "Delete view",
  "zone.return_here": "Set zone return pose here",
  "zone.go_return": "Go to zone return pose",
  "hand.return_here": "Set hand return pose here",
  "hand.go_return": "Go to hand return pose",
  "hand.return_clear": "Clear hand return pose",
  "hand.area_reset": "Reset hand tracking area",
  "power_on.set_pose": "Set power-on pose",
  "power_on.use_current": "Use current pose at power-on",
  "power_on.use_preset": "Use preset pose at power-on",
  "power_on.go": "Go to power-on pose",
  sleep: "Put camera to sleep",
  wake: "Wake camera",
  factory_reset: "Factory reset camera",
};

export const ACTION_HELP: Record<string, string> = {
  "gimbal.move": "Move the gimbal to pan and tilt angles, optionally over a duration. Moving does not stop tracking; use the explicit stop-tracking step when tracking is active.",
  "gimbal.stop": "Stop any pan, tilt or turning motion immediately.",
  "gimbal.turn": "Start continuous pan or tilt rotation at the given speeds. Turning leaves tracking as it is; use the explicit stop-tracking step and stop it with gimbal.stop.",
  "zoom.move": "Zoom to a factor at slow, medium or fast speed, then stop at the target.",
  "zoom.stop": "Stop any zoom movement immediately.",
  "preset.save": "Save the current pose or a supplied pose into a preset slot, optionally naming it and setting its recall mode.",
  "preset.set_mode": "Choose which tracking mode a preset applies when it is recalled.",
  "preset.recall": "Move to a saved preset pose and apply its stored tracking mode.",
  "preset.rename": "Change the name of a saved preset slot.",
  "preset.delete": "Remove a preset from a slot.",
  "view.save": "Save a named view with the current or supplied pose; the result contains the new view id.",
  "view.go": "Move the camera to a saved view.",
  "view.rename": "Change the name of a saved view.",
  "view.delete": "Delete a saved view.",
  "zone.return_here": "Store the current pose as the zone return pose.",
  "zone.go_return": "Move the camera to the stored zone return pose.",
  "hand.return_here": "Store the current pose as the hand return pose.",
  "hand.go_return": "Move the camera to the stored hand return pose.",
  "hand.return_clear": "Clear the stored hand return pose.",
  "hand.area_reset": "Reset the hand tracking pan and tilt area to its default.",
  "power_on.set_pose": "Store a supplied pose as the power-on pose.",
  "power_on.use_current": "Use the current live pose as the power-on pose.",
  "power_on.use_preset": "Use the pose from a preset as the power-on pose.",
  "power_on.go": "Move the camera to its stored power-on pose.",
  sleep: "Put the camera into sleep mode; wake it with the wake action.",
  wake: "Wake the camera from sleep mode.",
  factory_reset: "Erase all camera settings and presets and restart the camera. Requires explicit confirmation and restarts the camera.",
};

export const VALUE_LABELS: Record<string, string> = {
  off: "Off",
  on: "On",
  auto: "Auto",
  manual: "Manual",
  static: "Static (hold pose)",
  normal: "Normal",
  upper_body: "Upper body",
  close_up: "Close-up",
  headless: "Headless",
  lower_body: "Lower body",
  hand: "Hand",
  group: "Group",
  standard: "Standard",
  headroom: "Headroom",
  sport: "Sport",
  lazy: "Lazy",
  slow: "Slow",
  fast: "Fast",
  very_fast: "Very fast",
  wide: "Wide",
  medium: "Medium",
  narrow: "Narrow",
  custom: "Custom (read-only)",
  long_shot: "Long shot",
  medium_long_shot: "Medium long shot",
  medium_shot: "Medium shot",
  medium_close_up: "Medium close-up",
  big_close_up: "Big close-up",
  head_removal: "Head removal",
  face: "Face",
  global: "Whole frame",
  left: "Left",
  right: "Right",
  continuous: "Continuous",
  single: "Single",
  black: "Black",
  image: "Image",
  own_image: "Own image",
  "50hz": "50 Hz",
  "60hz": "60 Hz",
  weak: "Weak",
  strong: "Strong",
  own: "Own pose",
  preset_0: "Preset 0",
  preset_1: "Preset 1",
  preset_2: "Preset 2",
  unset: "Unset",
  keep: "Keep current mode",
  "high-speed": "High speed",
};

export const PANEL_DEFS: PanelDef[] = [
  {
    id: "overview",
    label: "Overview",
    help: "Live camera status, connection state and quick actions. Every panel below edits the camera through the daemon's protocol 2 description.",
    prefixes: ["asleep", "on_air."],
    settings: ["asleep", "on_air.active", "on_air.apps"],
    actions: ["factory_reset"],
    quickSettings: [
      { path: "tracking.mode", label: "Tracking mode" },
      { path: "gimbal.pan", label: "Pan" },
      { path: "gimbal.tilt", label: "Tilt" },
      { path: "zoom.factor", label: "Zoom" },
      { path: "image.brightness", label: "Brightness" },
      { path: "image.frame_rate", label: "Frame rate" },
    ],
    quickActions: ["wake", "sleep", "gimbal.stop", "zoom.stop", "factory_reset"],
  },
  {
    id: "image",
    label: "Image",
    help: "Picture appearance, white balance and mirroring. All ranges and writability come from the daemon description.",
    prefixes: ["image."],
    settings: [],
    actions: [],
  },
  {
    id: "exposure",
    label: "Exposure",
    help: "Exposure mode, metering, shutter and gain. Set exposure mode to manual before editing time or gain.",
    prefixes: ["exposure."],
    settings: [],
    actions: [],
  },
  {
    id: "focus",
    label: "Focus",
    help: "Autofocus mode, metering region and manual focus position.",
    prefixes: ["focus."],
    settings: [],
    actions: [],
  },
  {
    id: "framing",
    label: "Framing",
    help: "Automatic framing zoom, shot size, speed and framing offsets.",
    prefixes: ["framing."],
    settings: [],
    actions: [],
  },
  {
    id: "zoom",
    label: "Zoom",
    help: "Digital zoom factor and field of view, with explicit zoom and stop actions.",
    prefixes: ["zoom."],
    settings: [],
    actions: ["zoom.move", "zoom.stop"],
  },
  {
    id: "tracking",
    label: "Tracking",
    help: "Tracking mode, tracking profile and speed, target feedback and hand gestures.",
    prefixes: ["tracking.", "gestures."],
    settings: [],
    actions: [],
  },
  {
    id: "gimbal",
    label: "Gimbal",
    help: "Live gimbal angles, pan direction and move, turn or stop actions. Moving while tracking is active asks whether to stop tracking first.",
    prefixes: ["gimbal."],
    settings: [],
    actions: ["gimbal.move", "gimbal.turn", "gimbal.stop"],
  },
  {
    id: "presets",
    label: "Presets",
    help: "Saved preset poses and the preset actions that create, recall, rename, delete or retune their recall mode.",
    prefixes: ["presets"],
    settings: [],
    actions: [
      "preset.save",
      "preset.recall",
      "preset.set_mode",
      "preset.rename",
      "preset.delete",
    ],
  },
  {
    id: "views",
    label: "Views",
    help: "Saved camera views and the actions that save, recall, rename or delete them.",
    prefixes: ["views"],
    settings: [],
    actions: ["view.save", "view.go", "view.rename", "view.delete"],
  },
  {
    id: "zones",
    label: "Zones",
    help: "Tracking zone limits, zone follow behavior and return-pose actions.",
    prefixes: ["zone."],
    settings: [],
    actions: ["zone.return_here", "zone.go_return"],
  },
  {
    id: "hand",
    label: "Hand",
    help: "Hand gesture tracking, allowed pan/tilt area and hand return-pose actions.",
    prefixes: ["hand."],
    settings: [],
    actions: [
      "hand.return_here",
      "hand.go_return",
      "hand.return_clear",
      "hand.area_reset",
    ],
  },
  {
    id: "audio",
    label: "Audio",
    help: "Microphone switch, volume, noise reduction and automatic gain. Toggling the microphone restarts the camera.",
    prefixes: ["audio."],
    settings: [],
    actions: [],
  },
  {
    id: "led",
    label: "LED",
    help: "Status LED brightness and blink control.",
    prefixes: ["led."],
    settings: [],
    actions: [],
  },
  {
    id: "usb",
    label: "USB",
    help: "USB identity and product name. Renaming restarts the camera and takes tens of seconds to reappear.",
    prefixes: ["usb."],
    settings: [],
    actions: [],
  },
  {
    id: "sleep",
    label: "Sleep",
    help: "Automatic sleep, sleep background and wake zoom, with explicit sleep and wake actions.",
    prefixes: ["sleep."],
    settings: [],
    actions: ["sleep", "wake"],
  },
  {
    id: "power_on",
    label: "Power on",
    help: "Power-on tracking mode, initial pose and stored start picture settings, plus the actions that set or apply the power-on pose.",
    prefixes: ["power_on."],
    settings: [],
    actions: [
      "power_on.set_pose",
      "power_on.use_current",
      "power_on.use_preset",
      "power_on.go",
    ],
  },
];

export const GROUP_LABELS: Record<string, string> = {
  status: "Status",
  on_air: "On air",
  gimbal: "Gimbal",
  zoom: "Zoom",
  tracking: "Tracking",
  gestures: "Gesture tracking",
  framing: "Framing",
  zone: "Zone tracking",
  hand: "Hand tracking",
  presets: "Presets",
  views: "Views",
  exposure: "Exposure",
  image: "Picture",
  focus: "Focus",
  audio: "Microphone",
  led: "LED",
  usb: "USB",
  sleep: "Sleep",
  power_on: "Power-on behavior",
  "power_on.settings": "Start picture settings at power-on",
  beacon: "Beacon",
};

export const SETTING_ORDER: string[] = [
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

export function settingLabel(path: string, fallback: string): string {
  return SETTING_LABELS[path] ?? fallback;
}

export function settingHelp(path: string): string | undefined {
  return SETTING_HELP[path];
}

export function actionLabel(action: string, fallback: string): string {
  return ACTION_LABELS[action] ?? fallback;
}

export function actionHelp(action: string): string | undefined {
  return ACTION_HELP[action];
}

export function groupLabel(segment: string): string {
  if (GROUP_LABELS[segment]) {
    return GROUP_LABELS[segment];
  }
  return segment
    .replace(/[_-]+/g, " ")
    .replace(/\b\w/g, (letter) => letter.toUpperCase());
}

export function valueLabel(value: string): string {
  const label = VALUE_LABELS[value];
  if (label) {
    return label;
  }
  if (value.startsWith("raw:")) {
    return `Raw ${value.slice(4)}`;
  }
  return value
    .replace(/[_-]+/g, " ")
    .replace(/\b\w/g, (letter) => letter.toUpperCase());
}

export function sectionLabel(path: string): string | null {
  if (path.startsWith("power_on.settings.")) {
    return "Start picture settings at power-on";
  }
  const first = path.split(".")[0];
  if (first === "gestures") {
    return "Gesture tracking";
  }
  if (first === "zone") {
    return "Zone tracking";
  }
  if (first === "hand") {
    return "Hand tracking";
  }
  if (first === "tracking") {
    return "Tracking";
  }
  if (first === "audio") {
    return "Microphone";
  }
  if (first === "sleep") {
    return "Auto-sleep and background";
  }
  return null;
}

export function unitLabel(unit: string | undefined): string {
  switch (unit) {
    case "deg":
      return "deg";
    case "deg/s":
      return "deg/s";
    case "factor":
      return "x";
    case "us":
      return "us";
    case "K":
      return "K";
    case "percent":
      return "%";
    case "s":
      return "s";
    case "fraction":
      return "fraction";
    case "fps":
      return "fps";
    default:
      return unit ?? "";
  }
}
