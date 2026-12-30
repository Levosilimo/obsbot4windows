use super::*;

impl State {
    pub fn scroll_by(&mut self, delta: f32) -> Vec<Effect> {
        if let Some(ModalState::Editor(editor)) = self.modal.as_mut() {
            let next = (editor.scroll + delta).clamp(0.0, editor.scroll_max.max(0.0));
            if (next - editor.scroll).abs() > 0.01 {
                editor.scroll = next;
                return vec![Effect::Redraw];
            }
            return Vec::new();
        }
        if self.profile_modal().is_some() {
            let lines = (delta / 24.0).round() as i32;
            if lines != 0 {
                return self.profile_scroll(lines);
            }
            return Vec::new();
        }
        if self.sidebar_scroll_max > 0.0
            && self
                .sidebar_scroll_rect
                .contains(self.pointer.0, self.pointer.1)
        {
            let next = (self.sidebar_scroll + delta).clamp(0.0, self.sidebar_scroll_max);
            if (next - self.sidebar_scroll).abs() > 0.01 {
                self.sidebar_scroll = next;
                return vec![Effect::Redraw];
            }
            return Vec::new();
        }
        let next = (self.scroll + delta).clamp(0.0, self.scroll_max.max(0.0));
        if (next - self.scroll).abs() > 0.01 {
            self.scroll = next;
            vec![Effect::Redraw]
        } else {
            Vec::new()
        }
    }

    pub fn char_input(&mut self, ch: char) -> Vec<Effect> {
        if let Some(ModalState::Editor(editor)) = self.modal.as_mut()
            && self.focus == Some(Hit::ModalField(editor.focus))
            && !(matches!(editor.target, crate::editor::EditorTarget::Params { .. })
                && editor
                    .focused()
                    .is_some_and(|field| field.kind != crate::binding::FieldKind::Number))
            && let Some(field) = editor.focused_mut()
        {
            field.insert_char(ch);
            editor.error = None;
            return vec![Effect::Redraw];
        }
        if self.modal.is_some() || self.context_menu.is_some() {
            return Vec::new();
        }
        if self.settings_search_focus {
            if !ch.is_control() {
                self.settings_query.push(ch);
                return vec![Effect::Redraw];
            }
            return Vec::new();
        }
        if ch == '/' {
            let searchable = self.panel().is_some_and(|panel| {
                panel.kind == crate::panels::PanelKind::Settings
                    && (!panel.settings.is_empty() || !panel.actions.is_empty())
            });
            if !searchable {
                return Vec::new();
            }
            self.settings_search_focus = true;
            self.focus = Some(Hit::SettingsSearch);
            self.focus_visible = true;
            self.last_event = "search settings".into();
            return vec![Effect::Redraw];
        }
        Vec::new()
    }

    pub fn paste_text(&mut self, text: &str) -> Vec<Effect> {
        if let Some(ModalState::Editor(editor)) = self.modal.as_mut()
            && self.focus == Some(Hit::ModalField(editor.focus))
            && !(matches!(editor.target, crate::editor::EditorTarget::Params { .. })
                && editor
                    .focused()
                    .is_some_and(|field| field.kind != crate::binding::FieldKind::Number))
            && let Some(field) = editor.focused_mut()
        {
            field.insert_text(text);
            editor.error = None;
            return vec![Effect::Redraw];
        }
        if self.settings_search_focus && self.modal.is_none() {
            self.settings_query.push_str(text);
            return vec![Effect::Redraw];
        }
        Vec::new()
    }

    pub fn key_input(&mut self, key: u32) -> Vec<Effect> {
        self.key_input_mod(key, false)
    }

    pub fn key_input_mod(&mut self, key: u32, shift: bool) -> Vec<Effect> {
        if self.context_menu.is_some() {
            return match key {
                0x1B => self.close_context_menu(),
                0x09 => self.move_focus(shift),
                0x26 | 0x28 => self.move_focus(key == 0x26),
                0x0D | 0x20 => match self.focus {
                    Some(hit @ Hit::ContextMenuItem(_)) => self.activate_hit(hit),
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            };
        }
        self.hide_tooltip();
        if self.settings_search_focus && self.modal.is_none() {
            return match key {
                0x1B => {
                    self.settings_query.clear();
                    self.settings_search_focus = false;
                    self.last_event = "search cleared".into();
                    vec![Effect::Redraw]
                }
                0x08 => {
                    self.settings_query.pop();
                    vec![Effect::Redraw]
                }
                0x0D => {
                    self.settings_search_focus = false;
                    vec![Effect::Redraw]
                }
                0x09 => {
                    self.settings_search_focus = false;
                    self.move_focus(shift)
                }
                0x26 | 0x28 => {
                    self.settings_search_focus = false;
                    self.move_focus(key == 0x26)
                }
                _ => Vec::new(),
            };
        }
        match self.modal.clone() {
            Some(ModalState::ProfileImport(_)) => match key {
                0x09 => self.move_focus(shift),
                0x26 | 0x28 => self.profile_scroll(if key == 0x26 { -1 } else { 1 }),
                0x21 => self.profile_scroll(-6),
                0x22 => self.profile_scroll(6),
                0x25 | 0x27 => self.move_focus(key == 0x27),
                0x0D | 0x20 => match self.focus {
                    Some(hit)
                        if matches!(
                            hit,
                            Hit::ProfileApply
                                | Hit::ProfileExportCurrent
                                | Hit::ProfileRestartApply
                                | Hit::ProfileRestartSkip
                                | Hit::ProfileCancel
                        ) =>
                    {
                        self.activate_hit(hit)
                    }
                    _ => Vec::new(),
                },
                0x1B => {
                    if self.hit_disabled_reason(Hit::ProfileCancel).is_none() {
                        self.activate_hit(Hit::ProfileCancel)
                    } else {
                        Vec::new()
                    }
                }
                _ => Vec::new(),
            },
            Some(ModalState::Editor(mut editor)) => {
                if matches!(editor.target, crate::editor::EditorTarget::Params { .. })
                    && matches!(key, 0x08 | 0x23 | 0x24 | 0x2E)
                    && editor
                        .focused()
                        .is_some_and(|field| field.kind != crate::binding::FieldKind::Number)
                {
                    self.modal = Some(ModalState::Editor(editor));
                    return vec![Effect::Redraw];
                }
                if matches!(editor.target, crate::editor::EditorTarget::Params { .. })
                    && matches!(key, 0x25..=0x28)
                    && editor.fields.get(editor.focus).is_some_and(|field| {
                        matches!(
                            field.kind,
                            crate::binding::FieldKind::Bool | crate::binding::FieldKind::Enum
                        )
                    })
                {
                    let index = editor.focus;
                    let direction = if key == 0x25 || key == 0x26 { -1 } else { 1 };
                    self.modal = Some(ModalState::Editor(editor));
                    return self.modal_cycle_choice(index, direction);
                }
                match key {
                    0x1B => self.cancel_modal(),
                    0x0D => {
                        if self.focus == Some(Hit::ModalCancel) {
                            self.cancel_modal()
                        } else {
                            self.modal = Some(ModalState::Editor(editor));
                            self.editor_commit()
                        }
                    }
                    0x20 if matches!(self.focus, Some(Hit::ModalConfirm | Hit::ModalCancel)) => {
                        if self.focus == Some(Hit::ModalCancel) {
                            self.cancel_modal()
                        } else {
                            self.modal = Some(ModalState::Editor(editor));
                            self.editor_commit()
                        }
                    }
                    0x09 => self.move_focus(shift),
                    0x08 => {
                        if let Some(field) = editor.focused_mut() {
                            field.backspace();
                        }
                        editor.error = None;
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                    0x2E => {
                        if let Some(field) = editor.focused_mut() {
                            field.delete();
                        }
                        editor.error = None;
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                    0x25 => {
                        if let Some(field) = editor.focused_mut() {
                            field.move_left();
                        }
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                    0x27 => {
                        if let Some(field) = editor.focused_mut() {
                            field.move_right();
                        }
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                    0x24 => {
                        if let Some(field) = editor.focused_mut() {
                            field.home();
                        }
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                    0x23 => {
                        if let Some(field) = editor.focused_mut() {
                            field.end();
                        }
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                    0x21 => {
                        let delta = -(editor.scroll_max / 4.0).max(64.0);
                        editor.scroll = (editor.scroll + delta).max(0.0);
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                    0x22 => {
                        let delta = (editor.scroll_max / 4.0).max(64.0);
                        editor.scroll = (editor.scroll + delta).min(editor.scroll_max);
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                    _ => {
                        self.modal = Some(ModalState::Editor(editor));
                        vec![Effect::Redraw]
                    }
                }
            }
            Some(ModalState::Confirm { .. }) => match key {
                0x0D | 0x20 => {
                    let focus = self.focus;
                    if focus == Some(Hit::ModalCancel) {
                        self.cancel_modal()
                    } else {
                        self.confirm_modal()
                    }
                }
                0x1B => self.cancel_modal(),
                0x09 => self.move_focus(shift),
                0x25 | 0x27 => self.move_focus(key == 0x27),
                _ => vec![Effect::Redraw],
            },
            None => match key {
                0x09 => self.move_focus(shift),
                0x1B => {
                    if self.overlay.has_active_draft()
                        && self.overlay_reset_disable_reason().is_none()
                    {
                        self.overlay_reset()
                    } else if self.focus.is_some() {
                        self.focus = None;
                        vec![Effect::Redraw]
                    } else {
                        Vec::new()
                    }
                }
                0x0D | 0x20 => match self.focus {
                    Some(hit) => self.activate_hit(hit),
                    None => Vec::new(),
                },
                0x21 => self.scroll_by(-360.0),
                0x22 => self.scroll_by(360.0),
                0x24 if matches!(self.focus, Some(Hit::OverlayGrip(_))) => {
                    self.overlay_nudge(-if shift { 5.0 } else { 1.0 }, 0.0)
                }
                0x27 if matches!(self.focus, Some(Hit::OverlayGrip(_))) => {
                    self.overlay_nudge(if shift { 5.0 } else { 1.0 }, 0.0)
                }
                0x26 if matches!(self.focus, Some(Hit::OverlayGrip(_))) => {
                    self.overlay_nudge(0.0, if shift { 5.0 } else { 1.0 })
                }
                0x28 if matches!(self.focus, Some(Hit::OverlayGrip(_))) => {
                    self.overlay_nudge(0.0, -if shift { 5.0 } else { 1.0 })
                }
                0x24 if self.focus == Some(Hit::GimbalPad) => self.nudge_gimbal(-1.0, 0.0),
                0x27 if self.focus == Some(Hit::GimbalPad) => self.nudge_gimbal(1.0, 0.0),
                0x26 if self.focus == Some(Hit::GimbalPad) => self.nudge_gimbal(0.0, 1.0),
                0x28 if self.focus == Some(Hit::GimbalPad) => self.nudge_gimbal(0.0, -1.0),
                0x25 if self.focus == Some(Hit::BrightnessSlider) => self.nudge_brightness(-1.0),
                0x27 if self.focus == Some(Hit::BrightnessSlider) => self.nudge_brightness(1.0),
                0x26 => self.scroll_by(-60.0),
                0x28 => self.scroll_by(60.0),
                0x4C => {
                    self.dark = !self.dark;
                    vec![Effect::ThemeChanged(self.dark), Effect::Redraw]
                }
                _ => Vec::new(),
            },
        }
    }
}
