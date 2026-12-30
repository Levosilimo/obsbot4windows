use obsbot_proto::description::Description;
use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState, Support, Usb};
use obsbot4windows_gui_core::editor::ModalState;
use obsbot4windows_gui_core::layout::Layout;
use obsbot4windows_gui_core::model::{Effect, Hit, RectF, State, UiCommand};
use obsbot4windows_gui_core::painter::{Painter, TextAlign, TextStyle};
use obsbot4windows_gui_core::preset_cards::data::{CARD_RECALL_TIMEOUT_MS, CardPose};
use obsbot4windows_gui_core::preset_cards::{CardKind, CardOutcomeStatus};
use obsbot4windows_gui_core::theme::Color;
use obsbot4windows_gui_core::view::View;
use obsbot4windows_gui_core::views::draw_views;
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct MockPainter {
    labels: Vec<String>,
    thumbnails: Vec<String>,
}

impl MockPainter {
    fn new() -> Self {
        Self {
            labels: Vec::new(),
            thumbnails: Vec::new(),
        }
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
    fn thumbnail(&mut self, path: &str, _rect: RectF) {
        self.thumbnails.push(path.to_string());
    }
    fn push_clip(&mut self, _rect: RectF) {}
    fn pop_clip(&mut self) {}
}

fn preset(slot: u32, name: &str, pan: f64, tilt: f64, zoom: f64) -> Value {
    json!({
        "slot": slot,
        "name": name,
        "pose": {"pan": pan, "tilt": tilt, "zoom": zoom},
    })
}

fn proto_state(
    presets: Vec<Value>,
    views: Vec<Value>,
    pan: f64,
    tilt: f64,
    zoom: f64,
    mode: &str,
) -> ProtoState {
    let mut state = ProtoState::new(true);
    for (path, value) in [
        ("asleep", json!(false)),
        ("on_air.active", json!(false)),
        ("on_air.apps", json!([])),
        ("gimbal.pan", json!(pan)),
        ("gimbal.tilt", json!(tilt)),
        ("tracking.mode", json!(mode)),
        ("tracking.target.detected", json!(false)),
        ("image.brightness", json!(55)),
        ("image.frame_rate", json!(30)),
        ("exposure.mode", json!("manual")),
        ("exposure.time", json!(7800)),
        ("exposure.gain", json!(4)),
        ("framing.auto_zoom", json!(true)),
        ("zoom.field_of_view", json!("wide")),
        ("zoom.factor", json!(zoom)),
        ("usb.name", json!("OBSBOT Tiny 2 Lite")),
        ("presets", json!(presets)),
        ("views", json!(views)),
        ("zone.area.pan", json!({"min": -150.0, "max": 150.0})),
        ("zone.area.tilt", json!({"min": -70.0, "max": 90.0})),
    ] {
        state.set(path, value);
    }
    state
}

fn connected_state(
    presets: Vec<Value>,
    views: Vec<Value>,
    pan: f64,
    tilt: f64,
    zoom: f64,
    mode: &str,
) -> State {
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
            state: proto_state(presets, views, pan, tilt, zoom, mode),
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

fn default_state() -> State {
    connected_state(
        vec![
            preset(0, "Desk", 12.5, -4.0, 1.0),
            preset(2, "Board", -40.0, 10.0, 2.0),
        ],
        vec![json!({"id": 1, "name": "Wide", "pose": {"pan": 0.0, "tilt": 0.0, "zoom": 1.0}})],
        12.5,
        -4.0,
        1.0,
        "normal",
    )
}

fn update_scene(
    state: &mut State,
    presets: Vec<Value>,
    views: Vec<Value>,
    pan: f64,
    tilt: f64,
    zoom: f64,
    mode: &str,
) {
    let proto = proto_state(presets, views, pan, tilt, zoom, mode);
    state.apply_state("sn:test", state.rev.unwrap_or(7) + 1, &proto);
}

fn command(effects: &[Effect]) -> UiCommand {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Command(command) => Some(command.clone()),
            _ => None,
        })
        .expect("command effect")
}

fn capture_effect(effects: &[Effect]) -> (CardKind, u32, String) {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::CaptureCardThumbnail {
                kind,
                key,
                cache_key,
            } => Some((*kind, *key, cache_key.clone())),
            _ => None,
        })
        .expect("capture effect")
}

fn open_panel(state: &mut State, id: &str) {
    let index = state
        .panels
        .iter()
        .position(|panel| panel.id == id)
        .expect("panel");
    state.activate_hit(Hit::Nav(index));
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

#[test]
fn pose_comparison_tolerances_and_missing_values_are_pure() {
    let target = CardPose {
        pan: 10.0,
        tilt: -5.0,
        zoom: 1.5,
    };
    assert!(target.within(CardPose {
        pan: 10.5,
        tilt: -5.5,
        zoom: 1.54
    }));
    assert!(!target.within(CardPose {
        pan: 11.0,
        tilt: -5.0,
        zoom: 1.5
    }));
    assert!(!target.within(CardPose {
        pan: 10.0,
        tilt: -5.0,
        zoom: 1.6
    }));
    assert!(CardPose::from_value(&json!({"pan": 1.0, "tilt": 2.0})).is_none());
    let delta = target.delta(CardPose {
        pan: 11.0,
        tilt: -4.0,
        zoom: 1.25,
    });
    assert!((delta.pan - 1.0).abs() < 1e-9);
    assert!((delta.tilt - 1.0).abs() < 1e-9);
    assert!((delta.zoom + 0.25).abs() < 1e-9);
}

#[test]
fn cards_parse_slots_ids_and_cache_keys_sanitize_and_hash() {
    let state = default_state();
    let presets =
        obsbot4windows_gui_core::preset_cards::data::parse_cards(&state, CardKind::Preset);
    assert_eq!(presets.cards.len(), 2);
    assert_eq!(presets.cards[0].key, 0);
    assert_eq!(presets.cards[1].display_name(), "Board");
    let views = obsbot4windows_gui_core::preset_cards::data::parse_cards(&state, CardKind::View);
    assert_eq!(views.cards[0].key, 1);
    assert_eq!(views.cards[0].name, "Wide");
    let key = presets.cards[0].cache_key(&state);
    assert!(key.contains("sn_test-preset-0-"));
    assert!(
        key.chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    );
    let changed = obsbot4windows_gui_core::preset_cards::data::StoredCard {
        name: "Desk renamed".into(),
        ..presets.cards[0].clone()
    };
    assert_ne!(key, changed.cache_key(&state));
    let next = obsbot4windows_gui_core::preset_cards::data::next_free_slot(&state);
    assert_eq!(next, Some(1));
}

#[test]
fn save_preset_project_prefills_live_pose_mode_and_confirms() {
    let mut state = default_state();
    state.set_clock_ms(1000);
    let _effects = state.activate_hit(Hit::CardSaveCurrent(CardKind::Preset));
    assert!(matches!(state.modal, Some(ModalState::Editor(_))));
    state.set_editor_text("Home".into());
    state.editor_commit();
    assert!(matches!(state.modal, Some(ModalState::Confirm { .. })));
    let effects = state.activate_hit(Hit::ModalConfirm);
    let cmd = command(&effects);
    let UiCommand::Act { action, params } = cmd.clone() else {
        panic!("expected act");
    };
    assert_eq!(action, "preset.save");
    assert_eq!(params["slot"].as_f64(), Some(1.0));
    assert!(params["slot"].is_u64());
    assert_eq!(params["name"], json!("Home"));
    assert_eq!(params["mode"], json!("normal"));
    assert_eq!(params["pose"]["pan"].as_f64(), Some(12.5));
    assert_eq!(params["pose"]["tilt"].as_f64(), Some(-4.0));
    assert_eq!(params["pose"]["zoom"].as_f64(), Some(1.0));

    update_scene(
        &mut state,
        vec![
            preset(0, "Desk", 12.5, -4.0, 1.0),
            preset(1, "Home", 12.5, -4.0, 1.0),
            preset(2, "Board", -40.0, 10.0, 2.0),
        ],
        vec![json!({"id": 1, "name": "Wide", "pose": {"pan": 0.0, "tilt": 0.0, "zoom": 1.0}})],
        12.5,
        -4.0,
        1.0,
        "normal",
    );
    state.apply_command_finished(&cmd, Ok(()));
    let outcome = state.last_card_outcome.as_ref().expect("outcome");
    assert_eq!(outcome.status, CardOutcomeStatus::Saved);
    assert_eq!(outcome.key, Some(1));
    assert!(outcome.detail.contains("Home"));
    assert_eq!(
        state.card_modes.get("preset:1").map(String::as_str),
        Some("normal")
    );
}

#[test]
fn card_outcome_elapsed_excludes_confirmation_dialog_wait() {
    let mut state = default_state();
    state.set_clock_ms(1000);
    state.activate_hit(Hit::CardSaveCurrent(CardKind::Preset));
    state.set_editor_text("Home".into());
    state.editor_commit();
    assert!(matches!(state.modal, Some(ModalState::Confirm { .. })));
    state.set_clock_ms(17_000);
    let effects = state.activate_hit(Hit::ModalConfirm);
    let cmd = command(&effects);
    update_scene(
        &mut state,
        vec![
            preset(0, "Desk", 12.5, -4.0, 1.0),
            preset(1, "Home", 12.5, -4.0, 1.0),
            preset(2, "Board", -40.0, 10.0, 2.0),
        ],
        vec![],
        12.5,
        -4.0,
        1.0,
        "normal",
    );
    state.set_clock_ms(17_045);
    state.apply_command_finished(&cmd, Ok(()));
    let outcome = state.last_card_outcome.as_ref().expect("outcome");
    assert_eq!(outcome.status, CardOutcomeStatus::Saved);
    assert_eq!(outcome.elapsed_ms, 45);
    assert!(state.last_draft_summary().is_none());
}

#[test]
fn canceling_card_flows_clears_temporary_action_drafts() {
    let mut state = default_state();
    state.activate_hit(Hit::CardSaveCurrent(CardKind::Preset));
    assert!(
        state
            .last_draft_summary()
            .is_some_and(|draft| draft.contains("preset.save"))
    );
    state.editor_cancel();
    assert!(state.last_draft_summary().is_none());

    state.activate_hit(Hit::CardSaveCurrent(CardKind::Preset));
    state.set_editor_text("Home".into());
    state.editor_commit();
    assert!(matches!(state.modal, Some(ModalState::Confirm { .. })));
    assert!(
        state
            .last_draft_summary()
            .is_some_and(|draft| draft.contains("preset.save"))
    );
    state.activate_hit(Hit::ModalCancel);
    assert!(state.last_draft_summary().is_none());
    assert!(state.action_drafts.is_empty());
}

#[test]
fn save_view_uses_name_validation_and_new_id_readback() {
    let mut state = default_state();
    state.set_clock_ms(500);
    state.activate_hit(Hit::CardSaveCurrent(CardKind::View));
    state.set_editor_text("Close".into());
    state.editor_commit();
    let effects = state.activate_hit(Hit::ModalConfirm);
    let cmd = command(&effects);
    let UiCommand::Act { action, params } = cmd.clone() else {
        panic!("expected act");
    };
    assert_eq!(action, "view.save");
    assert_eq!(params["name"], json!("Close"));
    assert_eq!(params["pose"]["pan"].as_f64(), Some(12.5));
    update_scene(
        &mut state,
        vec![
            preset(0, "Desk", 12.5, -4.0, 1.0),
            preset(2, "Board", -40.0, 10.0, 2.0),
        ],
        vec![
            json!({"id": 1, "name": "Wide", "pose": {"pan": 0.0, "tilt": 0.0, "zoom": 1.0}}),
            json!({"id": 2, "name": "Close", "pose": {"pan": 12.5, "tilt": -4.0, "zoom": 1.0}}),
        ],
        12.5,
        -4.0,
        1.0,
        "normal",
    );
    state.apply_command_finished(&cmd, Ok(()));
    let outcome = state.last_card_outcome.as_ref().expect("outcome");
    assert_eq!(outcome.status, CardOutcomeStatus::Saved);
    assert_eq!(outcome.key, Some(2));
}

#[test]
fn rename_delete_and_mode_confirmations_produce_readback_outcomes() {
    let mut state = default_state();
    state.set_clock_ms(200);
    state.activate_hit(Hit::CardRename(CardKind::View, 1));
    state.set_editor_text("Framed".into());
    state.editor_commit();
    assert!(matches!(state.modal, Some(ModalState::Confirm { .. })));
    let effects = state.activate_hit(Hit::ModalConfirm);
    let rename = command(&effects);
    update_scene(
        &mut state,
        vec![
            preset(0, "Desk", 12.5, -4.0, 1.0),
            preset(2, "Board", -40.0, 10.0, 2.0),
        ],
        vec![json!({"id": 1, "name": "Framed", "pose": {"pan": 0.0, "tilt": 0.0, "zoom": 1.0}})],
        12.5,
        -4.0,
        1.0,
        "normal",
    );
    state.apply_command_finished(&rename, Ok(()));
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Renamed)
    );

    state.activate_hit(Hit::CardDelete(CardKind::Preset, 2));
    assert!(matches!(state.modal, Some(ModalState::Confirm { .. })));
    let effects = state.activate_hit(Hit::ModalConfirm);
    let delete = command(&effects);
    update_scene(
        &mut state,
        vec![preset(0, "Desk", 12.5, -4.0, 1.0)],
        vec![json!({"id": 1, "name": "Framed", "pose": {"pan": 0.0, "tilt": 0.0, "zoom": 1.0}})],
        12.5,
        -4.0,
        1.0,
        "normal",
    );
    state.apply_command_finished(&delete, Ok(()));
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::Deleted)
    );

    state.activate_hit(Hit::CardSetMode(CardKind::Preset, 0));
    assert!(matches!(state.modal, Some(ModalState::Editor(_))));
    state.set_editor_text("upper_body".into());
    state.editor_commit();
    let effects = state.activate_hit(Hit::ModalConfirm);
    let set_mode = command(&effects);
    state.apply_command_finished(&set_mode, Ok(()));
    assert_eq!(
        state
            .last_card_outcome
            .as_ref()
            .map(|outcome| outcome.status),
        Some(CardOutcomeStatus::ModeSet)
    );
    assert_eq!(
        state.card_modes.get("preset:0").map(String::as_str),
        Some("upper_body")
    );
}

#[test]
fn more_settings_editor_sends_picture_settings_and_summarizes_the_card() {
    let mut state = default_state();
    state.card_modes.insert("preset:0".into(), "normal".into());
    state.activate_hit(Hit::CardSetMode(CardKind::Preset, 0));
    assert!(matches!(state.modal, Some(ModalState::Editor(_))));
    state.activate_hit(Hit::ModalField(9));
    state.set_editor_text("60".into());
    state.editor_commit();
    let Some(ModalState::Confirm { details, .. }) = state.modal.clone() else {
        panic!("expected confirmation");
    };
    assert!(details.iter().any(|d| d.contains("contrast 60")));
    let effects = state.activate_hit(Hit::ModalConfirm);
    let cmd = command(&effects);
    let UiCommand::Act { action, params } = cmd.clone() else {
        panic!("expected act");
    };
    assert_eq!(action, "preset.set_mode");
    assert_eq!(params["slot"], json!(0));
    assert!(params["slot"].is_u64());
    assert_eq!(params["mode"], json!("normal"));
    assert_eq!(params["contrast"], json!(60));
    assert!(params.get("threshold").is_none());
    assert!(params.get("clear").is_none());
    state.apply_command_finished(&cmd, Ok(()));
    assert_eq!(
        state.card_pictures.get("preset:0").map(String::as_str),
        Some("contrast 60")
    );
    assert_eq!(
        state.card_modes.get("preset:0").map(String::as_str),
        Some("normal")
    );
}

#[test]
fn more_settings_scroll_reaches_clear_at_the_bottom() {
    let mut state = default_state();
    state.card_modes.insert("preset:0".into(), "normal".into());
    state.activate_hit(Hit::CardSetMode(CardKind::Preset, 0));
    render(&mut state);
    let max_scroll = match &state.modal {
        Some(ModalState::Editor(editor)) => editor.scroll_max,
        _ => panic!("expected editor"),
    };
    assert!(max_scroll > 64.0, "max scroll was {max_scroll}");
    let effects = state.scroll_by(max_scroll + 1000.0);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Redraw))
    );
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Clear picture settings"))
    );
}

#[test]
fn more_settings_choice_chips_steppers_and_keyboard_cycle_fields() {
    let mut state = default_state();
    state.card_modes.insert("preset:0".into(), "normal".into());
    state.activate_hit(Hit::CardSetMode(CardKind::Preset, 0));
    let field_text = |state: &State, index: usize| -> String {
        match &state.modal {
            Some(ModalState::Editor(editor)) => editor.fields[index].text.clone(),
            _ => panic!("expected editor"),
        }
    };
    assert_eq!(field_text(&state, 0), "normal");
    state.key_input(0x27);
    assert_eq!(field_text(&state, 0), "upper_body");
    let upper_body = match &state.modal {
        Some(ModalState::Editor(editor)) => editor.fields[0]
            .choices
            .iter()
            .position(|choice| choice == "upper_body")
            .expect("upper_body choice"),
        _ => panic!("expected editor"),
    };
    state.activate_hit(Hit::ModalChoice(0, upper_body));
    assert_eq!(field_text(&state, 0), "upper_body");
    state.activate_hit(Hit::ModalField(7));
    state.activate_hit(Hit::ModalChoice(7, 1));
    assert_eq!(field_text(&state, 7), "off");
    state.activate_hit(Hit::ModalClearField(7));
    assert_eq!(field_text(&state, 7), "");
    state.activate_hit(Hit::ModalChoice(7, 1));
    state.activate_hit(Hit::ModalField(9));
    state.activate_hit(Hit::ModalStep(9, 1));
    assert_eq!(field_text(&state, 9), "0");
    state.activate_hit(Hit::ModalStep(9, 1));
    assert_eq!(field_text(&state, 9), "1");
    state.activate_hit(Hit::ModalClearField(9));
    assert_eq!(field_text(&state, 9), "");
    state.activate_hit(Hit::ModalField(9));
    state.set_editor_text("60".into());
    state.activate_hit(Hit::ModalField(2));
    state.activate_hit(Hit::ModalChoice(2, 0));
    state.activate_hit(Hit::ModalField(3));
    state.activate_hit(Hit::ModalChoice(3, 0));
    state.editor_commit();
    let effects = state.activate_hit(Hit::ModalConfirm);
    let cmd = command(&effects);
    let UiCommand::Act { action, params } = cmd else {
        panic!("expected act");
    };
    assert_eq!(action, "preset.set_mode");
    assert_eq!(params["mode"], json!("upper_body"));
    assert_eq!(params["focus_mode"], json!("continuous"));
    assert_eq!(params["focus_region"], json!("face"));
    assert_eq!(params["white_balance_auto"], json!(false));
    assert_eq!(params["contrast"], json!(60));
}

#[test]
fn recall_waits_for_settle_and_reports_reached_or_mismatch_with_numbers() {
    let mut state = default_state();
    state.set_clock_ms(1000);
    let effects = state.activate_hit(Hit::CardRecall(CardKind::Preset, 0));
    let recall = command(&effects);
    let UiCommand::Act { action, params } = &recall else {
        panic!("expected act");
    };
    assert_eq!(action, "preset.recall");
    assert_eq!(params["slot"], json!(0));
    assert!(params["slot"].is_u64());
    assert!(state.card_recall_active());
    state.apply_command_finished(&recall, Ok(()));
    assert!(state.card_recall_active());
    assert!(state.card_recall_tick(1400).is_empty());
    let effects = state.card_recall_tick(1700);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Redraw))
    );
    assert!(!state.card_recall_active());
    let outcome = state.last_card_outcome.as_ref().expect("outcome");
    assert_eq!(outcome.status, CardOutcomeStatus::Reached);
    assert!(outcome.detail.contains("12.5"));

    update_scene(
        &mut state,
        vec![preset(0, "Desk", 12.5, -4.0, 1.0)],
        vec![],
        -30.0,
        20.0,
        2.0,
        "normal",
    );
    state.set_clock_ms(2000);
    let effects = state.activate_hit(Hit::CardRecall(CardKind::Preset, 0));
    let recall = command(&effects);
    state.apply_command_finished(&recall, Ok(()));
    state.card_recall_tick(2600);
    state.card_recall_tick(2000 + CARD_RECALL_TIMEOUT_MS + 10);
    let outcome = state.last_card_outcome.as_ref().expect("outcome");
    assert_eq!(outcome.status, CardOutcomeStatus::Mismatch);
    assert!(outcome.detail.contains("target"));
    assert!(outcome.detail.contains("actual"));
    assert!(outcome.detail.contains("Δpan"));
    let card_outcome = state
        .card_outcome_for(CardKind::Preset, 0)
        .expect("inline outcome");
    assert_eq!(card_outcome.status, CardOutcomeStatus::Mismatch);
}

#[test]
fn recall_flags_observed_mode_mismatch_and_command_timeout() {
    let mut state = default_state();
    state.set_clock_ms(3000);
    state.activate_hit(Hit::CardSetMode(CardKind::Preset, 0));
    state.set_editor_text("upper_body".into());
    state.editor_commit();
    let effects = state.activate_hit(Hit::ModalConfirm);
    let set_mode = command(&effects);
    state.apply_command_finished(&set_mode, Ok(()));
    let effects = state.activate_hit(Hit::CardRecall(CardKind::Preset, 0));
    let recall = command(&effects);
    state.apply_command_finished(&recall, Ok(()));
    state.card_recall_tick(3600);
    state.card_recall_tick(4200);
    let outcome = state.last_card_outcome.as_ref().expect("outcome");
    assert_eq!(outcome.status, CardOutcomeStatus::Mismatch);
    assert!(
        outcome
            .detail
            .contains("mode target upper_body actual normal")
    );

    state.set_clock_ms(5000);
    let effects = state.activate_hit(Hit::CardRecall(CardKind::View, 1));
    let recall = command(&effects);
    let UiCommand::Act { action, params } = &recall else {
        panic!("expected act");
    };
    assert_eq!(action, "view.go");
    assert_eq!(params["id"], json!(1));
    assert!(params["id"].is_u64());
    assert!(!state.card_recall_tick(13_100).is_empty());
    let outcome = state.last_card_outcome.as_ref().expect("outcome");
    assert_eq!(outcome.status, CardOutcomeStatus::Failed);
    assert!(outcome.detail.contains("did not finish"));
    assert!(recall.label().contains("view.go"));
}

#[test]
fn thumbnails_are_explicit_gated_keyed_and_clearable() {
    let mut state = default_state();
    let effects = state.activate_hit(Hit::CardThumbnail(CardKind::Preset, 0));
    assert!(state.last_event.contains("Start the preview"));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::CaptureCardThumbnail { .. }))
    );
    assert!(
        state
            .card_thumbnail(
                &obsbot4windows_gui_core::preset_cards::data::parse_cards(&state, CardKind::Preset)
                    .cards[0]
            )
            .is_none()
    );

    state.preview.state = obsbot4windows_gui_core::preview::PreviewState::Running;
    state.preview.frames = 1;
    let effects = state.activate_hit(Hit::CardThumbnail(CardKind::Preset, 0));
    let (kind, key, cache_key) = capture_effect(&effects);
    assert_eq!(kind, CardKind::Preset);
    assert_eq!(key, 0);
    let card = obsbot4windows_gui_core::preset_cards::data::parse_cards(&state, CardKind::Preset)
        .cards
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(cache_key, card.cache_key(&state));
    state.apply_card_thumbnail(cache_key.clone(), Ok("/tmp/thumb.png".into()));
    assert_eq!(state.card_thumbnail(&card), Some("/tmp/thumb.png"));
    let clear = state.activate_hit(Hit::CardClearThumbnails);
    assert!(
        clear
            .iter()
            .any(|effect| matches!(effect, Effect::ClearCardThumbnails))
    );
    assert!(state.card_thumbnails.is_empty());
    state.apply_card_thumbnail(cache_key.clone(), Err("no frame".into()));
    assert_eq!(state.card_thumbnail_error(&card), Some("no frame"));
    assert!(state.card_thumbnail(&card).is_none());
}

#[test]
fn cards_render_with_actions_and_advanced_forms_below_a_collapsed_section() {
    let mut state = default_state();
    open_panel(&mut state, "presets");
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Presets · 2"))
    );
    assert!(painter.labels.iter().any(|label| label.contains("Desk")));
    assert!(painter.labels.iter().any(|label| label.contains("Recall")));
    assert!(
        !painter
            .labels
            .iter()
            .any(|label| label.contains("Save a preset"))
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| matches!(hit, Hit::CardRecall(CardKind::Preset, 0)))
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| matches!(hit, Hit::CardAdvancedToggle))
    );
    state.activate_hit(Hit::CardAdvancedToggle);
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Save a preset"))
    );
}

#[test]
fn stale_card_clicks_fail_locally_and_device_change_resets_state() {
    let mut state = default_state();
    state.preview.state = obsbot4windows_gui_core::preview::PreviewState::Running;
    state.preview.frames = 1;
    state.apply_card_thumbnail("sn_test-preset-0-abc".into(), Ok("/tmp/a.png".into()));
    update_scene(
        &mut state,
        vec![preset(0, "Desk", 12.5, -4.0, 1.0)],
        vec![json!({"id": 1, "name": "Wide", "pose": {"pan": 0.0, "tilt": 0.0, "zoom": 1.0}})],
        12.5,
        -4.0,
        1.0,
        "normal",
    );
    let effects = state.activate_hit(Hit::CardDelete(CardKind::Preset, 2));
    assert!(
        state
            .error
            .as_deref()
            .unwrap_or("")
            .contains("no longer available")
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Command(_)))
    );

    let effects = state.activate_hit(Hit::CardClearThumbnails);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ClearCardThumbnails))
    );
    assert!(state.card_thumbnails.is_empty());
}
