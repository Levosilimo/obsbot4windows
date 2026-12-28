use accesskit::Role;
use obsbot_proto::description::Description;
use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState, Support, Usb};
use obsbot4windows_gui_core::a11y::{build_tree, node_id_for_hit, resolve_node_hit};
use obsbot4windows_gui_core::editor::ModalState;
use obsbot4windows_gui_core::layout::Layout;
use obsbot4windows_gui_core::model::{Effect, Hit, RectF, State, UiCommand};
use obsbot4windows_gui_core::painter::{Painter, TextAlign, TextStyle};
use obsbot4windows_gui_core::theme::Color;
use obsbot4windows_gui_core::view::View;
use obsbot4windows_gui_core::views::draw_views;
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct MockPainter {
    labels: Vec<String>,
}

impl MockPainter {
    fn new() -> Self {
        Self { labels: Vec::new() }
    }
}

impl Painter for MockPainter {
    fn fill_round(&mut self, _rect: RectF, _radius: f32, _color: Color) {}
    fn stroke_round(&mut self, _rect: RectF, _radius: f32, _color: Color, _width: f32) {}
    fn circle(&mut self, _center: (f32, f32), _radius: f32, _color: Color) {}
    fn ring(&mut self, _center: (f32, f32), _radius: f32, _color: Color, _width: f32) {}
    fn line(&mut self, _from: (f32, f32), _to: (f32, f32), _color: Color, _width: f32) {}
    fn text(
        &mut self,
        _rect: RectF,
        value: &str,
        _style: TextStyle,
        _color: Color,
        _align: TextAlign,
    ) {
        self.labels.push(value.to_string());
    }
    fn measure_text(&mut self, value: &str, style: TextStyle) -> (f32, f32) {
        (
            value.chars().count() as f32 * style.size * 0.55,
            style.size * 1.4,
        )
    }
    fn preview_frame(&mut self, _pixels: &[u8], _size: (u32, u32), _seq: u64, _rect: RectF) {}
    fn push_clip(&mut self, _rect: RectF) {}
    fn pop_clip(&mut self) {}
}

fn proto_state() -> ProtoState {
    let mut state = ProtoState::new(true);
    for (path, value) in [
        ("asleep", json!(false)),
        ("on_air.active", json!(false)),
        ("on_air.apps", json!([])),
        ("gimbal.pan", json!(12.5)),
        ("gimbal.tilt", json!(-4.0)),
        ("tracking.mode", json!("normal")),
        ("tracking.target.detected", json!(false)),
        ("image.brightness", json!(55)),
        ("image.contrast", json!(50)),
        ("image.saturation", json!(50)),
        ("image.hue", json!(50)),
        ("image.sharpness", json!(50)),
        ("image.white_balance.auto", json!(true)),
        ("image.white_balance.temperature", json!(5600)),
        ("image.mirror", json!(false)),
        ("image.frame_rate", json!(30)),
        ("exposure.mode", json!("manual")),
        ("exposure.time", json!(7800)),
        ("exposure.gain", json!(4)),
        ("framing.auto_zoom", json!(true)),
        ("zoom.field_of_view", json!("wide")),
        ("zoom.factor", json!(1.0)),
        ("usb.name", json!("OBSBOT Tiny 2 Lite")),
        ("presets", json!([])),
        ("views", json!([])),
        ("zone.area.pan", json!({"min": -150.0, "max": 150.0})),
        ("zone.area.tilt", json!({"min": -70.0, "max": 90.0})),
        ("zone.return", json!({"pan": 0.0, "tilt": 0.0, "zoom": 1.0})),
        (
            "tracking.target.box",
            json!({"left": 0.1, "top": 0.2, "right": 0.4, "bottom": 0.6}),
        ),
        (
            "power_on.start.pose",
            json!({"pan": 0.0, "tilt": 0.0, "zoom": 1.0}),
        ),
    ] {
        state.set(path, value);
    }
    state
}

fn connected_state() -> State {
    let desc: Description = obsbot_device::models::tiny2lite::description::description();
    let device = Device {
        id: "sn:test".into(),
        name: "OBSBOT Tiny 2 Lite".into(),
        model: "tiny2lite".into(),
        support: Support::Tested,
        serial: None,
        firmware: Some("6.2.5.3".into()),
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
        description: desc,
    };
    let mut states = BTreeMap::new();
    states.insert(
        device.id.clone(),
        RevState {
            rev: 7,
            state: proto_state(),
        },
    );
    let mut state = State::new(false);
    state.apply_hello(&HelloOk {
        protocol: 2,
        daemon: "test".into(),
        devices: vec![device],
        states,
    });
    state
}

fn render(state: &mut State) -> MockPainter {
    let mut painter = MockPainter::new();
    let layout = Layout::for_client(1180.0, 820.0);
    {
        let mut view = View::new(&mut painter, state);
        draw_views(&mut view, &layout);
    }
    painter
}

fn panel_id(state: &State, id: &str) -> usize {
    state
        .panels
        .iter()
        .position(|panel| panel.id == id)
        .expect("panel")
}

fn command(effects: &[Effect]) -> Option<UiCommand> {
    effects.iter().find_map(|effect| match effect {
        Effect::Command(command) => Some(command.clone()),
        _ => None,
    })
}

fn setting_index(state: &State, path: &str) -> usize {
    state
        .panel_setting_paths
        .iter()
        .position(|item| item == path)
        .expect("setting index")
}

fn action_index(state: &State, name: &str) -> usize {
    state
        .panel_action_names
        .iter()
        .position(|item| item == name)
        .expect("action index")
}

fn param_index(state: &State, action: &str, param: &str) -> usize {
    state
        .action(action)
        .unwrap()
        .params
        .keys()
        .position(|key| key == param)
        .expect("param index")
}

fn edit_text(state: &mut State, text: &str) {
    let Some(ModalState::Editor(editor)) = state.modal.clone() else {
        panic!("editor modal expected");
    };
    let current = editor
        .focused()
        .map(|field| field.text.clone())
        .unwrap_or_default();
    for _ in current.chars() {
        state.key_input(0x08);
    }
    for ch in text.chars() {
        state.char_input(ch);
    }
}

#[test]
fn native_gui_inventory_reaches_every_described_setting_and_action() {
    let mut state = connected_state();
    let panels = state.panels.clone();
    let mut covered_settings = 0usize;
    let mut covered_actions = 0usize;
    for (index, panel) in panels.iter().enumerate() {
        state.apply_panel_hit(Hit::Nav(index));
        state.settings_scope_all = true;
        state.collapsed_sections.clear();
        let painter = render(&mut state);
        let labels = painter.labels.clone();
        assert!(
            state.hits.iter().any(|(hit, _)| *hit == Hit::Nav(index)),
            "sidebar hit missing for {}",
            panel.label
        );
        if panel.id == "overview" {
            assert!(labels.iter().any(|label| label == "Factory reset"));
            assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::OverviewReset));
            covered_settings += panel.settings.len();
            covered_actions += panel.actions.len();
            continue;
        }
        for path in &panel.settings {
            let field = state.field(path).expect("field").clone();
            assert!(
                labels
                    .iter()
                    .any(|label| label.contains(&field.label.chars().take(20).collect::<String>())),
                "setting label {} for {path} not rendered on {}",
                field.label,
                panel.label
            );
            covered_settings += 1;
        }
        let mut action_hits = vec![false; panel.actions.len()];
        let max = state.scroll_max.max(0.0);
        let mut scroll = 0.0_f32;
        loop {
            state.scroll = scroll.min(state.scroll_max.max(0.0));
            let _ = render(&mut state);
            for (hit, _) in &state.hits {
                if let Hit::ActionRun(index) = hit
                    && *index < action_hits.len()
                {
                    action_hits[*index] = true;
                }
            }
            if scroll >= max || max <= 0.0 {
                break;
            }
            scroll = (scroll + 300.0).min(max);
        }
        for (action_pos, name) in panel.actions.iter().enumerate() {
            let action = state.action(name).expect("action").clone();
            assert!(
                labels.iter().any(|label| label.contains(&action.label.chars().take(24).collect::<String>())),
                "action label {} for {name} not rendered on {}",
                action.label,
                panel.label
            );
            assert!(action_hits[action_pos], "run hit missing for {name}");
            covered_actions += 1;
        }
        if panel.settings.is_empty() && panel.actions.is_empty() {
            continue;
        }
    }
    let desc: Description = obsbot_device::models::tiny2lite::description::description();
    assert_eq!(covered_settings, desc.settings.len());
    assert_eq!(covered_actions, desc.actions.len());
}

#[test]
fn native_gui_field_controls_cover_all_types_with_validation_and_readback() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    let mirror = setting_index(&state, "image.mirror");
    let effects = state.apply_panel_hit(Hit::FieldToggle(mirror));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Set {
            path: "image.mirror".into(),
            value: Value::Bool(true)
        })
    );
    state.apply_command_finished(&command(&effects).unwrap(), Ok(()));

    let brightness = setting_index(&state, "image.brightness");
    let effects = state.apply_panel_hit(Hit::FieldStep(brightness, 1));
    assert!(effects.contains(&Effect::Redraw));
    assert_eq!(
        state
            .field_draft("image.brightness")
            .and_then(Value::as_f64),
        Some(56.0)
    );
    let effects = state.apply_panel_hit(Hit::FieldApply(brightness));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Set {
            path: "image.brightness".into(),
            value: json!(56)
        })
    );

    let mut proto = state.raw_state.clone().unwrap();
    proto.pending.insert("image.brightness".into(), json!(56));
    state.apply_state("sn:test", 8, &proto);
    assert!(
        state
            .hit_disabled_reason(Hit::FieldApply(brightness))
            .unwrap_or_default()
            .contains("pending")
    );
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Pending"));
    proto.pending.clear();
    proto.set("image.brightness", json!(56));
    state.apply_state("sn:test", 9, &proto);
    assert!(state.field_draft("image.brightness").is_none());

    state.apply_panel_hit(Hit::FieldEdit(brightness));
    edit_text(&mut state, "72");
    let effects = state.apply_panel_hit(Hit::ModalConfirm);
    assert!(effects.contains(&Effect::Redraw));
    assert_eq!(
        state
            .field_draft("image.brightness")
            .and_then(Value::as_f64),
        Some(72.0)
    );
    let effects = state.apply_panel_hit(Hit::FieldApply(brightness));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Set {
            path: "image.brightness".into(),
            value: json!(72)
        })
    );
    state.apply_panel_hit(Hit::FieldEdit(brightness));
    edit_text(&mut state, "999");
    let _ = state.apply_panel_hit(Hit::ModalConfirm);
    match &state.modal {
        Some(ModalState::Editor(editor)) => {
            assert!(
                editor
                    .error
                    .as_deref()
                    .unwrap_or("")
                    .contains("at most 100")
            );
        }
        other => panic!("editor should stay open after invalid input: {other:?}"),
    }
    state.apply_panel_hit(Hit::ModalCancel);
    state.field_drafts.remove("image.brightness");

    let usb = panel_id(&state, "usb");
    state.apply_panel_hit(Hit::Nav(usb));
    let usb_name = setting_index(&state, "usb.name");
    state.apply_panel_hit(Hit::FieldEdit(usb_name));
    edit_text(&mut state, "OBSBOT Test");
    state.apply_panel_hit(Hit::ModalConfirm);
    assert_eq!(state.field_draft("usb.name"), Some(&json!("OBSBOT Test")));
    let effects = state.apply_panel_hit(Hit::FieldApply(usb_name));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Set {
            path: "usb.name".into(),
            value: json!("OBSBOT Test")
        })
    );
    state.field_drafts.clear();
    state.apply_panel_hit(Hit::FieldEdit(usb_name));
    edit_text(&mut state, "bad\u{00e9}");
    let _ = state.apply_panel_hit(Hit::ModalConfirm);
    match &state.modal {
        Some(ModalState::Editor(editor)) => {
            assert!(editor.error.as_deref().unwrap_or("").contains("ASCII"));
        }
        other => panic!("ascii validation failed: {other:?}"),
    }
    state.apply_panel_hit(Hit::ModalCancel);

    let tracking = panel_id(&state, "tracking");
    state.apply_panel_hit(Hit::Nav(tracking));
    let mode = setting_index(&state, "tracking.mode");
    let field = state.field("tracking.mode").unwrap().clone();
    let options = field.allowed_values();
    let close = options
        .iter()
        .position(|value| value == "close_up")
        .unwrap();
    let effects = state.apply_panel_hit(Hit::FieldChoice(mode, close));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Set {
            path: "tracking.mode".into(),
            value: json!("close_up")
        })
    );

    let zones = panel_id(&state, "zones");
    state.apply_panel_hit(Hit::Nav(zones));
    let pan_range = setting_index(&state, "zone.area.pan");
    state.apply_panel_hit(Hit::FieldEdit(pan_range));
    let Some(ModalState::Editor(editor)) = &state.modal else {
        panic!("range editor");
    };
    assert_eq!(editor.fields.len(), 2);
    assert_eq!(editor.fields[0].text, "-150");
    assert_eq!(editor.fields[1].text, "150");
    let _ = state.apply_panel_hit(Hit::ModalConfirm);
    assert_eq!(
        state.field_draft("zone.area.pan"),
        Some(&json!({"min": -150.0, "max": 150.0}))
    );
    assert!(
        state
            .hit_disabled_reason(Hit::FieldApply(pan_range))
            .is_some()
    );
    state.field_drafts.remove("zone.area.pan");

    let zone_return = setting_index(&state, "zone.return");
    let field = state.field("zone.return").unwrap().clone();
    assert!(field.readonly);
    assert!(
        state
            .hit_disabled_reason(Hit::FieldEdit(zone_return))
            .is_some()
    );
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Pan 0 deg"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Tilt 0 deg"))
    );

    let presets = panel_id(&state, "presets");
    state.apply_panel_hit(Hit::Nav(presets));
    let painter = render(&mut state);
    let presets_label = state.field("presets").unwrap().label.clone();
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains(&presets_label.chars().take(20).collect::<String>()))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("No presets stored"))
    );

    let exposure = panel_id(&state, "exposure");
    state.apply_panel_hit(Hit::Nav(exposure));
    let auto_mode = setting_index(&state, "exposure.mode");
    let options = state.field("exposure.mode").unwrap().allowed_values();
    let auto = options.iter().position(|value| value == "auto").unwrap();
    state.field_drafts.clear();
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("exposure.gain"))
    );
    let gain = setting_index(&state, "exposure.gain");
    assert!(state.hit_disabled_reason(Hit::FieldStep(gain, 1)).is_none());
    state.apply_panel_hit(Hit::FieldChoice(auto_mode, auto));
    let mut proto = state.raw_state.clone().unwrap();
    proto.set("exposure.mode", json!("auto"));
    state.apply_state("sn:test", 10, &proto);
    assert!(state.hit_disabled_reason(Hit::FieldStep(gain, 1)).is_some());
}

#[test]
fn native_gui_action_forms_validate_confirm_and_report_errors() {
    let mut state = connected_state();
    let gimbal = panel_id(&state, "gimbal");
    state.apply_panel_hit(Hit::Nav(gimbal));
    let move_index = action_index(&state, "gimbal.move");
    let pan_param = param_index(&state, "gimbal.move", "pan");
    state.apply_panel_hit(Hit::ActionParamEdit(move_index, pan_param));
    edit_text(&mut state, "25.5");
    state.apply_panel_hit(Hit::ModalConfirm);
    assert_eq!(state.action_draft("gimbal.move", "pan"), Some(&json!(25.5)));
    let effects = state.apply_panel_hit(Hit::ActionRun(move_index));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Act {
            action: "gimbal.move".into(),
            params: json!({"pan": 25.5})
        })
    );
    let cmd = command(&effects).unwrap();
    state.apply_command_finished(&cmd, Err("camera refused".into()));
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Error:") && label.contains("camera refused"))
    );
    state.apply_command_finished(&cmd, Ok(()));

    let presets = panel_id(&state, "presets");
    state.apply_panel_hit(Hit::Nav(presets));
    let save = action_index(&state, "preset.save");
    let effects = state.apply_panel_hit(Hit::ActionRun(save));
    assert!(command(&effects).is_none());
    assert!(
        state
            .error
            .as_deref()
            .unwrap_or("")
            .contains("Preset slot is required")
    );
    let slot = param_index(&state, "preset.save", "slot");
    state.apply_panel_hit(Hit::ActionParamStep(save, slot, 1));
    let effects = state.apply_panel_hit(Hit::ActionRun(save));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Act {
            action: "preset.save".into(),
            params: json!({"slot": 1.0})
        })
    );
    let name = param_index(&state, "preset.save", "name");
    state.apply_panel_hit(Hit::ActionParamEdit(save, name));
    edit_text(&mut state, "Desk");
    state.apply_panel_hit(Hit::ModalConfirm);
    let mode_param = param_index(&state, "preset.save", "mode");
    let _ = match_action_choice(&mut state, save, mode_param, "normal");
    let effects = state.apply_panel_hit(Hit::ActionRun(save));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Act {
            action: "preset.save".into(),
            params: json!({"slot": 1.0, "name": "Desk", "mode": "normal"})
        })
    );
    state.action_drafts.clear();

    let mode = param_index(&state, "preset.set_mode", "mode");
    let set_mode = action_index(&state, "preset.set_mode");
    let mode_field = state
        .action("preset.set_mode")
        .unwrap()
        .params
        .get("mode")
        .unwrap()
        .clone();
    let keep = mode_field
        .values
        .iter()
        .position(|value| value == "keep")
        .unwrap();
    state.apply_panel_hit(Hit::ActionChoice(set_mode, mode, keep));
    let slot = param_index(&state, "preset.set_mode", "slot");
    state.apply_panel_hit(Hit::ActionParamStep(set_mode, slot, 1));
    let effects = state.apply_panel_hit(Hit::ActionRun(set_mode));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Act {
            action: "preset.set_mode".into(),
            params: json!({"slot": 1.0, "mode": "keep"})
        })
    );
    assert!(
        state
            .hit_disabled_reason(Hit::ActionParamClear(set_mode, slot))
            .is_some()
    );

    let overview = panel_id(&state, "overview");
    state.apply_panel_hit(Hit::Nav(overview));
    let effects = state.apply_panel_hit(Hit::OverviewReset);
    assert!(command(&effects).is_none());
    match &state.modal {
        Some(ModalState::Confirm {
            action,
            params,
            danger,
            ..
        }) => {
            assert_eq!(action, "factory_reset");
            assert_eq!(params["confirm"], json!(true));
            assert!(danger);
        }
        other => panic!("confirmation modal expected: {other:?}"),
    }
    let effects = state.apply_panel_hit(Hit::ModalCancel);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.modal.is_none());
    let _ = state.apply_panel_hit(Hit::OverviewReset);
    let effects = state.apply_panel_hit(Hit::ModalConfirm);
    assert_eq!(
        command(&effects),
        Some(UiCommand::Act {
            action: "factory_reset".into(),
            params: json!({"confirm": true})
        })
    );

    state.action_drafts.clear();
    let sleep = panel_id(&state, "sleep");
    state.apply_panel_hit(Hit::Nav(sleep));
    let wake = action_index(&state, "wake");
    let mut proto = state.raw_state.clone().unwrap();
    proto.set("asleep", json!(true));
    state.apply_state("sn:test", 11, &proto);
    let effects = state.apply_panel_hit(Hit::ActionRun(wake));
    assert_eq!(
        command(&effects),
        Some(UiCommand::Act {
            action: "wake".into(),
            params: json!({})
        })
    );
}

fn match_action_choice(
    state: &mut State,
    action: usize,
    param: usize,
    wanted: &str,
) -> Vec<Effect> {
    let view = state.panel_action_param(action, param).unwrap().1;
    let values = view.values;
    let option = values.iter().position(|value| value == wanted).unwrap();
    state.apply_panel_hit(Hit::ActionChoice(action, param, option))
}

#[test]
fn native_gui_scrolls_panels_and_edits_composite_pose_params() {
    let mut state = connected_state();
    let overview = panel_id(&state, "overview");
    state.apply_panel_hit(Hit::Nav(overview));
    let _ = render(&mut state);
    let power = panel_id(&state, "power_on");
    state.apply_panel_hit(Hit::Nav(power));
    let painter = render(&mut state);
    assert!(state.scroll_max > 0.0);
    assert!(painter.labels.iter().any(|label| label == "Power on"));
    state.key_input(0x22);
    assert!(state.scroll > 0.0);
    let before = state.scroll;
    state.key_input(0x21);
    assert!(state.scroll < before);
    state.key_input(0x22);
    state.scroll_by(100000.0);
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("power_on.mode"))
    );
    state.apply_panel_hit(Hit::Nav(panel_id(&state, "power_on")));

    let power_panel = panel_id(&state, "power_on");
    state.apply_panel_hit(Hit::Nav(panel_id(&state, "overview")));
    state.apply_panel_hit(Hit::Nav(power_panel));
    let action = action_index(&state, "power_on.set_pose");
    let pose = param_index(&state, "power_on.set_pose", "pose");
    state.apply_panel_hit(Hit::ActionParamEdit(action, pose));
    let Some(ModalState::Editor(editor)) = &state.modal else {
        panic!("pose editor");
    };
    assert_eq!(editor.fields.len(), 3);
    for ch in "30".chars() {
        state.char_input(ch);
    }
    state.key_input(0x09);
    state.char_input('0');
    state.key_input(0x09);
    for ch in "1.5".chars() {
        state.char_input(ch);
    }
    let effects = state.apply_panel_hit(Hit::ModalConfirm);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.action_draft("power_on.set_pose", "pose").is_some());
    let effects = state.apply_panel_hit(Hit::ActionRun(action));
    match command(&effects) {
        Some(UiCommand::Act { action, params }) => {
            assert_eq!(action, "power_on.set_pose");
            let pose = params.get("pose").expect("pose params");
            assert_eq!(pose["pan"], json!(30));
            assert_eq!(pose["tilt"], json!(0));
            assert_eq!(pose["zoom"], json!(1.5));
        }
        other => panic!("expected set_pose command: {other:?}"),
    }
}

#[test]
fn settings_search_matches_label_path_help_value_and_enum_labels() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    state.settings_scope_all = true;
    state.settings_query = "brightness".into();
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Brightness"));
    assert!(!painter.labels.iter().any(|label| label == "Contrast"));
    let brightness = setting_index(&state, "image.brightness");
    assert!(state.hits.iter().any(|(hit, _)| matches!(
        hit,
        Hit::FieldStep(index, _) | Hit::FieldEdit(index) if *index == brightness
    )));

    state.settings_query = "image.mirror".into();
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Mirror"));
    assert!(!painter.labels.iter().any(|label| label == "Brightness"));

    state.settings_query = "restarts".into();
    let painter = render(&mut state);
    assert!(!painter.labels.iter().any(|label| label == "Brightness"));

    let audio = panel_id(&state, "audio");
    state.apply_panel_hit(Hit::Nav(audio));
    state.settings_query = "restarts the camera".into();
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Microphone"));

    let zoom = panel_id(&state, "zoom");
    state.apply_panel_hit(Hit::Nav(zoom));
    let values = state.field("zoom.field_of_view").unwrap().allowed_values();
    let value = values.first().cloned().expect("zoom values");
    let display = obsbot4windows_gui_core::views::panel_fields::value_label(&value);
    state.settings_query = display.clone();
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Field of view"));
    state.settings_query = "1.0".into();
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Zoom"));
}

#[test]
fn common_scope_is_a_default_and_all_reaches_every_described_leaf() {
    let mut state = connected_state();
    let panels = state.panels.clone();
    state.settings_scope_all = false;
    state.settings_query.clear();
    state.settings_modified_only = false;
    for panel in &panels {
        let filtered = obsbot4windows_gui_core::filter::filter_panel(&state, panel);
        assert!(
            filtered.settings.len() <= panel.settings.len(),
            "common settings exceed all for {}",
            panel.id
        );
        if let Some(common) = obsbot4windows_gui_core::filter::common_paths(&panel.id) {
            for path in &panel.settings {
                let shown = filtered.settings.iter().any(|item| &item.path == path);
                assert_eq!(
                    shown,
                    common.contains(&path.as_str()),
                    "{path} on {}",
                    panel.id
                );
            }
        }
    }
    state.settings_scope_all = true;
    for panel in &panels {
        let filtered = obsbot4windows_gui_core::filter::filter_panel(&state, panel);
        assert_eq!(
            filtered.settings.len(),
            panel.settings.len(),
            "{}",
            panel.id
        );
        assert_eq!(filtered.actions.len(), panel.actions.len(), "{}", panel.id);
    }
    let image = panel_id(&state, "image");
    state.settings_scope_all = false;
    state.apply_panel_hit(Hit::Nav(image));
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Brightness"));
    assert!(!painter.labels.iter().any(|label| label == "Hue"));
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::SettingsScopeAll)
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::SettingsScopeCommon)
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::SettingsModifiedOnly)
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::SettingsSearch)
    );
}

#[test]
fn empty_filter_state_explains_filters_and_offers_clear_and_show_all() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    state.settings_query = "no-such-setting-zzz".into();
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("No settings or actions match"))
    );
    assert!(painter.labels.iter().any(|label| label.contains("query")));
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::SettingsClear));
    state.apply_panel_hit(Hit::SettingsModifiedOnly);
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("modified only"))
    );
    let effects = state.apply_panel_hit(Hit::SettingsClear);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.settings_query.is_empty());
    assert!(!state.settings_modified_only);
    assert!(!state.settings_scope_all);

    state.settings_scope_all = false;
    state.settings_query = "hue".into();
    state.settings_scope_all = true;
    let _ = render(&mut state);
    state.settings_query.clear();
    state.settings_scope_all = false;
    state.settings_modified_only = true;
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("No settings or actions match"))
    );
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::SettingsClear));
}

#[test]
fn dirty_summary_resets_individual_drafts_and_focuses_rows() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    let brightness = setting_index(&state, "image.brightness");
    let contrast = setting_index(&state, "image.contrast");
    state.apply_panel_hit(Hit::FieldStep(brightness, 1));
    state.apply_panel_hit(Hit::FieldStep(contrast, 1));
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Unsaved drafts"));
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Brightness = 56"))
    );
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::DirtyReset(0)));
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::DirtyFocus(0)));
    state.settings_modified_only = true;
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Brightness"));
    assert!(painter.labels.iter().any(|label| label == "Contrast"));
    assert_eq!(state.field_drafts.len(), 2);

    state.apply_panel_hit(Hit::DirtyReset(0));
    assert!(!state.field_drafts.contains_key("image.brightness"));
    assert!(state.field_drafts.contains_key("image.contrast"));
    state.apply_panel_hit(Hit::DirtyReset(0));
    assert!(state.field_drafts.is_empty());

    state.settings_modified_only = false;
    state.settings_query = "hue".into();
    state.apply_panel_hit(Hit::FieldStep(brightness, 1));
    let before = state.field_drafts.len();
    assert_eq!(before, 1);
    let _ = render(&mut state);
    let effects = state.apply_panel_hit(Hit::DirtyFocus(0));
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.settings_query.is_empty());
    assert_eq!(state.focus_path.as_deref(), Some("image.brightness"));
    let _ = render(&mut state);
    assert!(state.focus_path.is_none());
    assert!(matches!(
        state.focus,
        Some(Hit::FieldStep(index, _))
            | Some(Hit::FieldToggle(index))
            | Some(Hit::FieldChoice(index, _))
            | Some(Hit::FieldEdit(index))
            | Some(Hit::FieldApply(index))
            | Some(Hit::FieldClear(index))
            if index == brightness
    ));
}

#[test]
fn power_on_advanced_group_is_collapsed_by_default_and_folds() {
    let mut state = connected_state();
    let power = panel_id(&state, "power_on");
    state.apply_panel_hit(Hit::Nav(power));
    state.settings_scope_all = true;
    let _ = render(&mut state);
    let advanced = setting_index(&state, "power_on.settings.image.contrast");
    assert!(
        !state.hits.iter().any(|(hit, _)| match hit {
            Hit::FieldToggle(index)
            | Hit::FieldChoice(index, _)
            | Hit::FieldStep(index, _)
            | Hit::FieldEdit(index)
            | Hit::FieldApply(index)
            | Hit::FieldClear(index) => *index == advanced,
            _ => false,
        }),
        "advanced power-on setting should be collapsed by default"
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| matches!(hit, Hit::SectionToggle(_)))
    );
    let panel = state.panel().cloned().unwrap();
    let section = (0..6)
        .find(|index| {
            obsbot4windows_gui_core::filter::section_label_at(&state, &panel, *index)
                == Some(obsbot4windows_gui_core::filter::DEFAULT_COLLAPSED_SECTION)
        })
        .expect("power_on advanced section");
    state.apply_panel_hit(Hit::SectionToggle(section));
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Contrast at power-on"))
    );
    state.settings_query = "Contrast at power-on".into();
    let _ = render(&mut state);
    assert!(state.hits.iter().any(|(hit, _)| matches!(
        hit,
        Hit::FieldToggle(index) | Hit::FieldChoice(index, _) | Hit::FieldStep(index, _) | Hit::FieldEdit(index)
            if *index == advanced
    )));
}

#[test]
fn settings_search_shortcut_typing_paste_and_escape() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    let _ = render(&mut state);
    assert!(!state.settings_search_focus);
    let effects = state.char_input('/');
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.settings_search_focus);
    assert_eq!(state.focus, Some(Hit::SettingsSearch));
    state.char_input('b');
    state.char_input('r');
    state.char_input('i');
    assert_eq!(state.settings_query, "bri");
    state.paste_text("ght");
    assert_eq!(state.settings_query, "bright");
    let effects = state.key_input(0x1B);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.settings_query.is_empty());
    assert!(!state.settings_search_focus);
    state.apply_panel_hit(Hit::SettingsSearch);
    state.char_input('h');
    state.char_input('u');
    let effects = state.key_input(0x08);
    assert!(effects.contains(&Effect::Redraw));
    assert_eq!(state.settings_query, "h");
    state.key_input(0x0D);
    assert!(!state.settings_search_focus);
    assert_eq!(state.settings_query, "h");
}

#[test]
fn undo_requires_confirmation_restores_previous_value_and_clears_on_disconnect() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    let brightness = setting_index(&state, "image.brightness");
    assert!(state.hit_disabled_reason(Hit::UndoLastChange).is_some());
    state.apply_panel_hit(Hit::FieldStep(brightness, 1));
    let effects = state.apply_panel_hit(Hit::FieldApply(brightness));
    let set = command(&effects).unwrap();
    assert_eq!(
        set,
        UiCommand::Set {
            path: "image.brightness".into(),
            value: json!(56)
        }
    );
    state.apply_command_finished(&set, Ok(()));
    assert_eq!(
        state.undo_change().map(|undo| undo.path.as_str()),
        Some("image.brightness")
    );
    assert!(state.hit_disabled_reason(Hit::UndoLastChange).is_none());
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Undo last change"))
    );
    let effects = state.apply_panel_hit(Hit::UndoLastChange);
    assert!(command(&effects).is_none());
    assert!(matches!(state.modal, Some(ModalState::Confirm { .. })));
    let effects = state.apply_panel_hit(Hit::ModalConfirm);
    assert_eq!(
        command(&effects),
        Some(UiCommand::Set {
            path: "image.brightness".into(),
            value: json!(55)
        })
    );
    state.apply_command_finished(&command(&effects).unwrap(), Ok(()));
    assert!(state.undo_change().is_none());
    assert!(state.hit_disabled_reason(Hit::UndoLastChange).is_some());

    state.apply_panel_hit(Hit::FieldStep(brightness, 1));
    let effects = state.apply_panel_hit(Hit::FieldApply(brightness));
    state.apply_command_finished(&command(&effects).unwrap(), Ok(()));
    assert!(state.undo_change().is_some());
    state.disconnected("daemon gone");
    assert!(state.undo_change().is_none());
    assert!(state.field_drafts.is_empty());
    assert!(state.settings_undo.is_none());
}

#[test]
fn undo_is_disabled_when_previous_value_is_no_longer_valid() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    let brightness = setting_index(&state, "image.brightness");
    state.apply_panel_hit(Hit::FieldStep(brightness, 1));
    let effects = state.apply_panel_hit(Hit::FieldApply(brightness));
    state.apply_command_finished(&command(&effects).unwrap(), Ok(()));
    state.settings_undo.as_mut().unwrap().previous = json!(99999);
    assert!(
        state
            .hit_disabled_reason(Hit::UndoLastChange)
            .is_some_and(|reason| reason.contains("no longer valid"))
    );
}

#[test]
fn editor_focus_view_hides_when_modal_focus_leaves_field() {
    let mut state = connected_state();
    let _ = state.open_setting_editor("image.brightness");
    let _ = render(&mut state);
    let (index, text) = state.editor_focus_view().expect("editor focus");
    assert_eq!(text, "55");
    assert_eq!(state.editor_focus_index, Some(index));
    assert!(state.editor_focus_rect.is_some());
    state.focus = Some(Hit::ModalCancel);
    assert!(state.editor_focus_view().is_none());
    let _ = render(&mut state);
    assert!(state.editor_focus_index.is_none());
    let _ = state.apply_panel_hit(Hit::ModalCancel);
    let _ = render(&mut state);
    assert!(state.editor_focus_view().is_none());
}

#[test]
fn a11y_tree_covers_every_rendered_panel_control() {
    let mut state = connected_state();
    let panels = state.panels.clone();
    for (index, panel) in panels.iter().enumerate() {
        state.apply_panel_hit(Hit::Nav(index));
        state.settings_scope_all = true;
        state.collapsed_sections.clear();
        state.scroll = 0.0;
        let _ = render(&mut state);
        let update = build_tree(&state);
        assert!(update.tree.is_some(), "{}", panel.id);
        for (id, node) in &update.nodes {
            let label = node.label().unwrap_or_default();
            assert!(
                !label.trim().is_empty(),
                "empty a11y label on {} node {id:?} role {:?}",
                panel.id,
                node.role()
            );
        }
        for (hit, _, _) in &state.a11y_hits {
            let id = node_id_for_hit(*hit);
            assert!(
                update.nodes.iter().any(|(node_id, _)| *node_id == id),
                "missing a11y node for {hit:?} on {}",
                panel.id
            );
            assert_eq!(
                resolve_node_hit(&state, id),
                Some(*hit),
                "unresolved a11y node for {hit:?} on {}",
                panel.id
            );
        }
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, node)| node.role() == Role::Tab),
            "sidebar tabs missing on {}",
            panel.id
        );
    }
}

#[test]
fn keyboard_tab_sweep_reaches_every_rendered_focusable_control() {
    let mut state = connected_state();
    let panels = state.panels.clone();
    for (index, panel) in panels.iter().enumerate() {
        state.apply_panel_hit(Hit::Nav(index));
        state.settings_scope_all = true;
        state.collapsed_sections.clear();
        state.scroll = 0.0;
        let _ = render(&mut state);
        let order = state.focus_order();
        assert!(!order.is_empty(), "no focusable controls on {}", panel.id);
        for expected in &order {
            assert!(
                state.hit_disabled_reason(*expected).is_none(),
                "focus order contains disabled {expected:?} on {}",
                panel.id
            );
        }
        state.focus = None;
        state.focus_visible = false;
        for expected in &order {
            let effects = state.key_input(0x09);
            assert!(effects.contains(&Effect::Redraw));
            assert_eq!(
                state.focus.as_ref(),
                Some(expected),
                "tab order mismatch on {}",
                panel.id
            );
            assert!(state.focus_visible);
        }
        let last = *order.last().expect("focus order");
        assert_eq!(state.focus, Some(last));
        let first = order[0];
        state.focus = Some(first);
        let _ = state.key_input_mod(0x09, true);
        assert_eq!(state.focus, Some(last), "shift-tab wrap on {}", panel.id);
    }
}

#[test]
fn modal_editor_traps_tab_reaches_save_and_cancel_and_restores_focus() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    let brightness = setting_index(&state, "image.brightness");
    state.focus = Some(Hit::FieldEdit(brightness));
    let _ = state.open_setting_editor("image.brightness");
    let _ = render(&mut state);
    assert!(matches!(state.modal, Some(ModalState::Editor(_))));
    assert_eq!(state.focus, Some(Hit::ModalField(0)));
    let update = build_tree(&state);
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == Role::Dialog)
    );

    let _ = state.key_input(0x09);
    assert_eq!(state.focus, Some(Hit::ModalCancel));
    let _ = render(&mut state);
    assert!(state.editor_focus_view().is_none());
    let effects = state.char_input('9');
    assert!(effects.is_empty());
    match &state.modal {
        Some(ModalState::Editor(editor)) => assert_eq!(editor.fields[0].text, "55"),
        other => panic!("editor expected: {other:?}"),
    }

    let _ = state.key_input(0x09);
    assert_eq!(state.focus, Some(Hit::ModalConfirm));
    let _ = state.key_input(0x09);
    assert_eq!(state.focus, Some(Hit::ModalField(0)));
    let _ = state.key_input_mod(0x09, true);
    assert_eq!(state.focus, Some(Hit::ModalConfirm));
    let _ = state.key_input_mod(0x09, true);
    assert_eq!(state.focus, Some(Hit::ModalCancel));
    let _ = state.key_input(0x0D);
    assert!(state.modal.is_none());
    assert_eq!(state.focus, Some(Hit::FieldEdit(brightness)));

    let _ = state.open_setting_editor("image.brightness");
    edit_text(&mut state, "72");
    let _ = render(&mut state);
    let _ = state.key_input(0x09);
    assert_eq!(state.focus, Some(Hit::ModalCancel));
    let _ = state.key_input(0x09);
    assert_eq!(state.focus, Some(Hit::ModalConfirm));
    let effects = state.key_input(0x20);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.modal.is_none());
    assert_eq!(state.field_draft("image.brightness"), Some(&json!(72)));
}

#[test]
fn confirm_modal_traps_tab_and_escape_restores_focus() {
    let mut state = connected_state();
    let overview = panel_id(&state, "overview");
    state.apply_panel_hit(Hit::Nav(overview));
    state.focus = Some(Hit::OverviewReset);
    let mut effects = state.apply_panel_hit(Hit::OverviewReset);
    assert!(matches!(state.modal, Some(ModalState::Confirm { .. })));
    let _ = render(&mut state);
    let update = build_tree(&state);
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == Role::AlertDialog)
    );
    let start = state.focus.expect("confirm focus");
    assert!(matches!(start, Hit::ModalConfirm | Hit::ModalCancel));
    let _ = state.key_input(0x09);
    assert_ne!(state.focus, Some(start));
    assert!(matches!(
        state.focus,
        Some(Hit::ModalConfirm | Hit::ModalCancel)
    ));
    effects.extend(state.key_input(0x1B));
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.modal.is_none());
    assert_eq!(state.focus, Some(Hit::OverviewReset));
}

#[test]
fn switching_views_clears_stale_gimbal_pad_and_brightness_slider_hit_areas() {
    let mut state = connected_state();
    let overview = panel_id(&state, "overview");
    state.apply_panel_hit(Hit::Nav(overview));
    let _ = render(&mut state);
    assert!(state.gimbal_pad.w > 0.0 && state.gimbal_pad.h > 0.0);
    assert!(
        state.brightness_slider.w > 0.0 && state.brightness_slider.h > 0.0,
        "overview quick brightness control is drawn"
    );
    let pad = state.gimbal_pad;
    let slider = state.brightness_slider;

    let diagnostics = panel_id(&state, "diagnostics");
    state.apply_panel_hit(Hit::Nav(diagnostics));
    let _ = render(&mut state);
    assert_eq!(state.gimbal_pad, RectF::default());
    assert_eq!(state.brightness_slider, RectF::default());
    let effects = state.pointer_down(pad.x + pad.w * 0.75, pad.y + pad.h * 0.75);
    assert!(
        !effects.iter().any(|effect| matches!(
            effect,
            Effect::Command(UiCommand::Act { action, .. })
                if action == "gimbal.move" || action == "gimbal.turn"
        )),
        "stale overview gimbal pad must not react on Diagnostics"
    );
    let before = state.brightness_draft;
    let effects = state.pointer_down(slider.x + slider.w * 0.5, slider.y + slider.h * 0.5);
    assert_eq!(state.brightness_draft, before);
    assert!(!effects.iter().any(|effect| matches!(
        effect,
        Effect::Command(UiCommand::Set { path, .. }) if path == "image.brightness"
    )));
}
