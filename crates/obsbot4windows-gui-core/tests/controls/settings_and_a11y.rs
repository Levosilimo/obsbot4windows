use super::*;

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
    let update = build_tree(&state);
    let section_node = update
        .nodes
        .iter()
        .find(|(id, _)| *id == node_id_for_hit(Hit::SectionToggle(section)))
        .map(|(_, node)| node)
        .expect("section header a11y node");
    assert_eq!(section_node.role(), Role::Button);
    assert_eq!(section_node.is_selected(), None);
    assert!(section_node.supports_action(accesskit::Action::Click));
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
    assert_eq!(state.gimbal_pad, RectF::default());
    assert!(
        state.brightness_slider.w > 0.0 && state.brightness_slider.h > 0.0,
        "overview quick brightness control is drawn"
    );
    let slider = state.brightness_slider;
    let gimbal = panel_id(&state, "gimbal");
    state.apply_panel_hit(Hit::Nav(gimbal));
    let _ = render(&mut state);
    assert!(state.gimbal_pad.w > 0.0 && state.gimbal_pad.h > 0.0);
    let pad = state.gimbal_pad;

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

#[test]
fn primary_rows_use_human_copy_and_keep_protocol_details_in_tooltips() {
    let mut state = connected_state();
    let image = panel_id(&state, "image");
    state.apply_panel_hit(Hit::Nav(image));
    state.settings_scope_all = true;
    state.collapsed_sections.clear();
    let painter = render(&mut state);
    let raw_paths: Vec<String> = state.panels[image].settings.clone();
    for path in &raw_paths {
        assert!(
            !painter
                .labels
                .iter()
                .any(|label| label.contains(path.as_str())),
            "primary row copy leaked raw protocol path {path}"
        );
    }
    let brightness = setting_index(&state, "image.brightness");
    let tooltip = obsbot4windows_gui_core::a11y::hit_tooltip(&state, Hit::FieldStep(brightness, 1));
    assert!(tooltip.contains("image.brightness"));
    let constraints = state
        .field("image.brightness")
        .expect("brightness field")
        .constraints_text();
    assert!(tooltip.contains(&constraints));

    let audio = panel_id(&state, "audio");
    state.apply_panel_hit(Hit::Nav(audio));
    let painter = render(&mut state);
    assert!(painter.labels.iter().any(|label| label == "Microphone"));
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label == "Restarts camera")
    );
    let audio_path = state.panels[audio]
        .settings
        .iter()
        .find(|path| {
            state
                .field(path)
                .is_some_and(|field| field.label == "Microphone")
        })
        .cloned()
        .expect("microphone setting");
    assert!(
        !painter
            .labels
            .iter()
            .any(|label| label.contains(&audio_path))
    );

    state.available = false;
    let painter = render(&mut state);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("camera unavailable"))
    );
}
