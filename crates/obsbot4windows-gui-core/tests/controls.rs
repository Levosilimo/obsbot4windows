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
        Some(&json!({"min": -150, "max": 150}))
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
    assert!(painter.labels.iter().any(|label| label == "Gain"));
    assert!(
        !painter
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
fn native_gui_sleep_background_actions_choose_image_and_activate() {
    let mut state = connected_state();
    let sleep = panel_id(&state, "sleep");
    state.apply_panel_hit(Hit::Nav(sleep));
    let upload = action_index(&state, "sleep.background.upload");
    let effects = state.apply_panel_hit(Hit::ActionRun(upload));
    assert!(matches!(
        effects.as_slice(),
        [Effect::ChooseSleepBackground { upload: true }]
    ));
    let effects = state.sleep_background_command(true, "/tmp/background.jpg");
    assert_eq!(
        command(&effects),
        Some(UiCommand::Act {
            action: "sleep.background.upload".into(),
            params: json!({"path": "/tmp/background.jpg", "slot": 0})
        })
    );
    let cmd = command(&effects).unwrap();
    state.apply_command_finished(&cmd, Ok(()));
    let pending = state.take_pending_effects();
    assert!(pending.iter().any(|effect| matches!(
        effect,
        Effect::Command(UiCommand::Set { path, value })
            if path == "sleep.background" && value == &json!("image")
    )));
    let download = action_index(&state, "sleep.background.download");
    let effects = state.apply_panel_hit(Hit::ActionRun(download));
    assert!(matches!(
        effects.as_slice(),
        [Effect::ChooseSleepBackground { upload: false }]
    ));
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
            params: json!({"slot": 1})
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
            params: json!({"slot": 1, "name": "Desk", "mode": "normal"})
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
            params: json!({"slot": 1, "mode": "keep"})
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
            .any(|label| label == "Tracking mode at power-on")
    );
    assert!(
        !painter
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
fn stopping_preview_pauses_tracking_first_and_restores_it_after_stop() {
    let mut state = connected_state();
    state.preview.state = obsbot4windows_gui_core::preview::PreviewState::Running;
    let effects = state.activate_hit(Hit::PreviewStop);
    let pause = command(&effects).expect("tracking pause command");
    assert_eq!(
        pause,
        UiCommand::Set {
            path: "tracking.mode".into(),
            value: json!("static")
        }
    );
    assert!(!effects.contains(&Effect::PreviewStop));
    assert!(state.preview_stop_pending());

    state.apply_command_finished(&pause, Ok(()));
    let pending = state.take_pending_effects();
    let stop = pending
        .iter()
        .position(|effect| *effect == Effect::PreviewStop)
        .expect("preview stop after tracking pause");
    let (restore_index, restore) = pending
        .iter()
        .enumerate()
        .find_map(|(index, effect)| match effect {
            Effect::Command(command) => Some((index, command.clone())),
            _ => None,
        })
        .expect("tracking restore command");
    assert_eq!(
        restore,
        UiCommand::Set {
            path: "tracking.mode".into(),
            value: json!("normal")
        }
    );
    assert!(stop < restore_index);
    assert!(state.preview_stop_pending());

    state.apply_command_finished(&restore, Ok(()));
    assert!(!state.preview_stop_pending());
}

#[test]
fn stopping_preview_with_static_tracking_does_not_pause_or_restore() {
    let mut state = connected_state();
    state.tracking = Some("static".into());
    state.preview.state = obsbot4windows_gui_core::preview::PreviewState::Running;
    let effects = state.activate_hit(Hit::PreviewStop);
    assert!(effects.contains(&Effect::PreviewStop));
    assert!(command(&effects).is_none());
    assert!(!state.preview_stop_pending());
}

#[test]
fn sleeping_with_live_preview_pauses_tracking_before_preview_stop_and_sleep() {
    let mut state = connected_state();
    state.preview.state = obsbot4windows_gui_core::preview::PreviewState::Running;
    let effects = state.activate_hit(Hit::Sleep);
    let pause = command(&effects).expect("tracking pause command");
    assert_eq!(
        pause,
        UiCommand::Set {
            path: "tracking.mode".into(),
            value: json!("static")
        }
    );
    state.apply_command_finished(&pause, Ok(()));
    let pending = state.take_pending_effects();
    assert!(pending.contains(&Effect::PreviewStop));
    let sleep = pending
        .iter()
        .find_map(|effect| match effect {
            Effect::Command(command) => Some(command.clone()),
            _ => None,
        })
        .expect("sleep command after preview stop");
    assert_eq!(
        sleep,
        UiCommand::Act {
            action: "sleep".into(),
            params: json!({})
        }
    );
    assert!(!state.preview_stop_pending());
}

#[test]
fn failed_tracking_pause_still_stops_preview_without_restore() {
    let mut state = connected_state();
    state.preview.state = obsbot4windows_gui_core::preview::PreviewState::Running;
    let effects = state.activate_hit(Hit::PreviewStop);
    let pause = command(&effects).unwrap();
    state.apply_command_finished(&pause, Err("camera busy".into()));
    let pending = state.take_pending_effects();
    assert!(pending.contains(&Effect::PreviewStop));
    assert!(command(&pending).is_none());
    assert!(!state.preview_stop_pending());
}

#[path = "controls/settings_and_a11y.rs"]
mod settings_and_a11y;
