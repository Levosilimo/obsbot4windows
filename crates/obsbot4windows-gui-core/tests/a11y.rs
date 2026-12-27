use accesskit::{Role, Toggled};
use obsbot4windows_gui_core::a11y::{
    build_tree, build_tree_update, node_id_for_hit, resolve_node_hit,
};
use obsbot4windows_gui_core::model::{Hit, RectF, State};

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
