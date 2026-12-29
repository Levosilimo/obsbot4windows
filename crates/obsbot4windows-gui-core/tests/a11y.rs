use accesskit::{Role, Toggled};
use obsbot4windows_gui_core::a11y::{
    build_tree, build_tree_update, node_id_for_hit, resolve_node_hit,
};
use obsbot4windows_gui_core::model::{Hit, RectF, State};
use obsbot4windows_gui_core::preview::PreviewState;

#[test]
fn radio_choices_expose_toggled_state_and_click_action() {
    let mut state = State::new(false);
    state.settings_scope_all = true;
    state.tracking_modes = vec!["static".into(), "normal".into()];
    state.tracking = Some("normal".into());
    state.a11y_hits = vec![
        (
            Hit::SettingsScopeCommon,
            RectF::new(10.0, 10.0, 80.0, 28.0),
            false,
        ),
        (
            Hit::SettingsScopeAll,
            RectF::new(100.0, 10.0, 80.0, 28.0),
            false,
        ),
        (
            Hit::TrackingMode(0),
            RectF::new(10.0, 50.0, 80.0, 28.0),
            false,
        ),
        (
            Hit::TrackingMode(1),
            RectF::new(100.0, 50.0, 80.0, 28.0),
            false,
        ),
    ];
    let update = build_tree(&state);
    for (hit, expected) in [
        (Hit::SettingsScopeCommon, Toggled::False),
        (Hit::SettingsScopeAll, Toggled::True),
        (Hit::TrackingMode(0), Toggled::False),
        (Hit::TrackingMode(1), Toggled::True),
    ] {
        let node = update
            .nodes
            .iter()
            .find(|(id, _)| *id == node_id_for_hit(hit))
            .map(|(_, node)| node)
            .unwrap();
        assert_eq!(node.role(), Role::RadioButton);
        assert_eq!(node.toggled(), Some(expected));
        assert_eq!(node.is_selected(), None);
        assert!(node.supports_action(accesskit::Action::Click));
    }
}

#[test]
fn a11y_tree_exposes_controls_focus_and_slider_values() {
    let mut state = State::new(false);
    state.a11y_hits = vec![
        (Hit::Theme, RectF::new(10.0, 10.0, 80.0, 30.0), false),
        (Hit::Nav(0), RectF::new(10.0, 50.0, 180.0, 32.0), false),
        (
            Hit::BrightnessSlider,
            RectF::new(300.0, 120.0, 140.0, 30.0),
            false,
        ),
        (Hit::GimbalPad, RectF::new(300.0, 200.0, 260.0, 180.0), true),
    ];
    state.focus = Some(Hit::Nav(0));
    state.scale = 1.5;
    let update = build_tree(&state);
    assert_eq!(update.focus, node_id_for_hit(Hit::Nav(0)));
    assert!(update.tree.is_some());
    assert_eq!(update.nodes.len(), 5);
    let nav = update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id_for_hit(Hit::Nav(0)))
        .map(|(_, node)| node)
        .unwrap();
    assert_eq!(nav.role(), Role::Tab);
    assert_eq!(nav.label(), Some("Open Overview"));
    assert_eq!(nav.is_selected(), Some(true));
    let slider = update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id_for_hit(Hit::BrightnessSlider))
        .map(|(_, node)| node)
        .unwrap();
    assert_eq!(slider.role(), Role::Slider);
    assert!(slider.bounds().unwrap().x0 >= 450.0);
    let pad = update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id_for_hit(Hit::GimbalPad))
        .map(|(_, node)| node)
        .unwrap();
    assert!(pad.is_disabled());
    assert!(resolve_node_hit(&state, node_id_for_hit(Hit::Theme)) == Some(Hit::Theme));
    let incremental = build_tree_update(&state, false);
    assert!(incremental.tree.is_none());
}

#[test]
fn preview_action_labels_follow_conflict_and_error_states() {
    let mut state = State::new(false);
    state.a11y_hits = vec![
        (Hit::PreviewStart, RectF::new(10.0, 10.0, 90.0, 26.0), false),
        (Hit::PreviewStop, RectF::new(110.0, 10.0, 90.0, 26.0), false),
    ];
    for (preview_state, start, stop) in [
        (PreviewState::Idle, "Start preview", "Stop preview"),
        (PreviewState::Conflict, "Start anyway", "Cancel preview"),
        (PreviewState::Error, "Retry preview", "Cancel preview"),
        (PreviewState::Asleep, "Start preview", "Cancel preview"),
    ] {
        state.preview.state = preview_state;
        let update = build_tree(&state);
        let label = |hit| {
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == node_id_for_hit(hit))
                .and_then(|(_, node)| node.label().map(str::to_string))
        };
        assert_eq!(label(Hit::PreviewStart).as_deref(), Some(start));
        assert_eq!(label(Hit::PreviewStop).as_deref(), Some(stop));
    }
}

#[test]
fn a11y_nodes_carry_toggle_and_selection_state() {
    let mut state = State::new(false);
    state.fields.insert(
        "image.brightness".into(),
        obsbot4windows_gui_core::binding::FieldView {
            path: "image.brightness".into(),
            label: "Brightness".into(),
            kind: obsbot4windows_gui_core::binding::FieldKind::Range,
            readonly: false,
            writable: true,
            nullable: false,
            writable_null: false,
            readback: true,
            value: obsbot4windows_gui_core::binding::FieldValue::Number(42.0),
            unit: None,
            min: Some(0.0),
            max: Some(100.0),
            step: Some(1.0),
            precision: None,
            max_len: None,
            ascii: false,
            values: vec![],
            writable_values: vec![],
            components: vec![],
            pending: None,
            unread: false,
            asleep_behavior: obsbot4windows_gui_core::binding::AsleepKind::Unknown,
            requires: vec![],
            settle_ms: None,
            live: None,
            no_readback: false,
            warnings: Vec::new(),
        },
    );
    state.brightness_draft = Some(42.0);
    state.jog_mode = true;
    state.a11y_hits = vec![
        (Hit::JogToggle, RectF::new(10.0, 10.0, 90.0, 28.0), false),
        (
            Hit::BrightnessSlider,
            RectF::new(10.0, 50.0, 140.0, 28.0),
            false,
        ),
    ];
    let update = build_tree(&state);
    let jog = update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id_for_hit(Hit::JogToggle))
        .map(|(_, node)| node)
        .unwrap();
    assert_eq!(jog.role(), Role::CheckBox);
    assert_eq!(jog.toggled(), Some(Toggled::True));
    let slider = update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id_for_hit(Hit::BrightnessSlider))
        .map(|(_, node)| node)
        .unwrap();
    assert_eq!(slider.numeric_value(), Some(42.0));
    assert_eq!(slider.min_numeric_value(), Some(0.0));
    assert_eq!(slider.max_numeric_value(), Some(100.0));
    assert_eq!(slider.value(), Some("42"));
}

#[test]
fn tooltip_waits_for_dwell_and_hides_on_click() {
    let mut state = State::new(false);
    state.hits = vec![(Hit::Theme, RectF::new(10.0, 10.0, 80.0, 30.0))];
    state.hover = None;
    state.pointer_move_at(30.0, 20.0, 1_000);
    assert_eq!(state.hover, Some(Hit::Theme));
    assert!(state.tooltip.is_none());
    state.pointer_move_at(35.0, 22.0, 1_200);
    assert!(state.tooltip_tick(1_649).is_empty());
    assert!(state.tooltip.is_none());
    let effects = state.tooltip_tick(1_650);
    assert!(!effects.is_empty());
    let tooltip = state.tooltip.as_ref().unwrap();
    assert_eq!(tooltip.text, "Toggle theme");
    state.pointer_down(500.0, 500.0);
    assert!(state.tooltip.is_none());
    assert!(state.tooltip_tick(1_700).is_empty());
}

#[test]
fn tooltip_and_context_menu_use_a11y_only_and_disabled_hits() {
    let mut state = State::new(false);
    state.a11y_hits = vec![
        (
            Hit::BrightnessSlider,
            RectF::new(100.0, 100.0, 140.0, 30.0),
            false,
        ),
        (Hit::Theme, RectF::new(100.0, 200.0, 120.0, 30.0), true),
    ];
    state.pointer_move_at(150.0, 110.0, 1_000);
    assert_eq!(state.hover, Some(Hit::BrightnessSlider));
    let effects = state.tooltip_tick(1_700);
    assert!(!effects.is_empty());
    assert!(
        state
            .tooltip
            .as_ref()
            .is_some_and(|tooltip| !tooltip.text.is_empty())
    );
    let effects = state.pointer_right_down(150.0, 110.0);
    assert!(!effects.is_empty());
    let menu = state.context_menu.as_ref().expect("slider context menu");
    assert_eq!(menu.target, Hit::BrightnessSlider);
    assert!(!menu.entries.is_empty());
    state.key_input_mod(0x1B, false);
    state.pointer_move_at(150.0, 210.0, 2_000);
    assert_eq!(state.hover, Some(Hit::Theme));
    let effects = state.tooltip_tick(2_700);
    assert!(!effects.is_empty());
    assert!(
        state
            .tooltip
            .as_ref()
            .is_some_and(|tooltip| !tooltip.text.is_empty())
    );
}

#[test]
fn context_menu_opens_navigates_and_activates_by_keyboard() {
    let mut state = State::new(false);
    state.hits = vec![(Hit::Theme, RectF::new(10.0, 10.0, 80.0, 30.0))];
    let effects = state.pointer_right_down(20.0, 20.0);
    assert!(!effects.is_empty());
    let menu = state.context_menu.as_ref().unwrap();
    assert_eq!(menu.target, Hit::Theme);
    assert_eq!(menu.entries.len(), 1);
    assert_eq!(menu.entries[0].label, "Toggle theme");
    assert_eq!(state.focus, Some(Hit::ContextMenuItem(0)));
    let before = state.dark;
    let effects = state.key_input_mod(0x0D, false);
    assert!(!effects.is_empty());
    assert_eq!(state.dark, !before);
    assert!(state.context_menu.is_none());
    assert_eq!(state.focus, Some(Hit::Theme));
}

#[test]
fn context_menu_escape_and_outside_click_dismiss() {
    let mut state = State::new(false);
    state.hits = vec![(Hit::Theme, RectF::new(10.0, 10.0, 80.0, 30.0))];
    state.pointer_right_down(20.0, 20.0);
    assert!(state.context_menu.is_some());
    let effects = state.key_input_mod(0x1B, false);
    assert!(!effects.is_empty());
    assert!(state.context_menu.is_none());
    state.pointer_right_down(20.0, 20.0);
    assert!(state.context_menu.is_some());
    let effects = state.pointer_down(500.0, 500.0);
    assert!(!effects.is_empty());
    assert!(state.context_menu.is_none());
    state.pointer_right_down(500.0, 500.0);
    assert!(state.context_menu.is_none());
}

#[test]
fn context_menu_hover_items_and_a11y_roles() {
    let mut state = State::new(false);
    state.hits = vec![(Hit::Theme, RectF::new(10.0, 10.0, 80.0, 30.0))];
    state.pointer_right_down(20.0, 20.0);
    state.a11y_hits = vec![(
        Hit::ContextMenuItem(0),
        RectF::new(20.0, 20.0, 160.0, 30.0),
        false,
    )];
    let update = build_tree(&state);
    let item = update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id_for_hit(Hit::ContextMenuItem(0)))
        .map(|(_, node)| node)
        .unwrap();
    assert_eq!(item.role(), Role::MenuItem);
    assert_eq!(item.label(), Some("Toggle theme"));
    assert_eq!(
        resolve_node_hit(&state, node_id_for_hit(Hit::ContextMenuItem(0))),
        Some(Hit::ContextMenuItem(0))
    );
}

#[test]
fn keyboard_tab_order_skips_disabled_and_restores_backwards() {
    let mut state = State::new(false);
    state.a11y_hits = vec![
        (Hit::Theme, RectF::new(0.0, 0.0, 40.0, 20.0), false),
        (Hit::Sleep, RectF::new(0.0, 30.0, 40.0, 20.0), true),
        (Hit::Nav(0), RectF::new(0.0, 60.0, 40.0, 20.0), false),
        (Hit::Nav(1), RectF::new(0.0, 90.0, 40.0, 20.0), false),
    ];
    assert_eq!(
        state.focus_order(),
        vec![Hit::Theme, Hit::Nav(0), Hit::Nav(1)]
    );
    state.key_input_mod(0x09, false);
    assert_eq!(state.focus, Some(Hit::Theme));
    state.key_input_mod(0x09, false);
    assert_eq!(state.focus, Some(Hit::Nav(0)));
    state.key_input_mod(0x09, true);
    assert_eq!(state.focus, Some(Hit::Theme));
    state.key_input_mod(0x09, true);
    assert_eq!(state.focus, Some(Hit::Nav(1)));
    state.key_input_mod(0x0D, false);
    assert_eq!(state.focus, Some(Hit::Nav(1)));
    state.focus_visible = true;
    state.key_input_mod(0x1B, false);
    assert!(state.focus.is_none());
}

#[test]
fn arrow_keys_adjust_focused_brightness_slider() {
    let mut state = State::new(false);
    state.fields.insert(
        "image.brightness".into(),
        obsbot4windows_gui_core::binding::FieldView {
            path: "image.brightness".into(),
            label: "Brightness".into(),
            kind: obsbot4windows_gui_core::binding::FieldKind::Range,
            readonly: false,
            writable: true,
            nullable: false,
            writable_null: false,
            readback: true,
            value: obsbot4windows_gui_core::binding::FieldValue::Number(40.0),
            unit: None,
            min: Some(0.0),
            max: Some(100.0),
            step: Some(5.0),
            precision: None,
            max_len: None,
            ascii: false,
            values: vec![],
            writable_values: vec![],
            components: vec![],
            pending: None,
            unread: false,
            asleep_behavior: obsbot4windows_gui_core::binding::AsleepKind::Unknown,
            requires: vec![],
            settle_ms: None,
            live: None,
            no_readback: false,
            warnings: Vec::new(),
        },
    );
    state.focus = Some(Hit::BrightnessSlider);
    state.a11y_hits = vec![(
        Hit::BrightnessSlider,
        RectF::new(10.0, 10.0, 140.0, 28.0),
        false,
    )];
    state.key_input_mod(0x27, false);
    assert_eq!(state.brightness_draft, Some(45.0));
    state.key_input_mod(0x25, false);
    state.key_input_mod(0x25, false);
    assert_eq!(state.brightness_draft, Some(35.0));
}
