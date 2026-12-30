use super::*;

impl State {
    pub fn set_high_contrast(&mut self, enabled: bool) {
        self.high_contrast = enabled;
    }

    pub fn set_system_theme(&mut self, dark: bool) {
        self.dark = dark;
    }

    fn modal_scope_hit(hit: Hit) -> bool {
        matches!(
            hit,
            Hit::ModalConfirm
                | Hit::ModalCancel
                | Hit::ModalField(_)
                | Hit::ProfileApply
                | Hit::ProfileExportCurrent
                | Hit::ProfileRestartApply
                | Hit::ProfileRestartSkip
                | Hit::ProfileCancel
        )
    }

    pub fn focus_order(&self) -> Vec<Hit> {
        let modal = self.modal.is_some();
        let mut seen: Vec<Hit> = Vec::new();
        for (hit, _, disabled) in &self.a11y_hits {
            if *disabled {
                continue;
            }
            if Self::modal_scope_hit(*hit) != modal {
                continue;
            }
            if Self::modal_scope_hit(*hit) && !modal {
                continue;
            }
            if !seen.contains(hit) {
                seen.push(*hit);
            }
        }
        seen
    }

    fn a11y_rect(&self, hit: Hit) -> Option<RectF> {
        self.a11y_hits
            .iter()
            .find(|(candidate, _, _)| *candidate == hit)
            .map(|(_, rect, _)| *rect)
    }

    fn ensure_focus_visible(&mut self) {
        let Some(hit) = self.focus else {
            return;
        };
        let Some(rect) = self.a11y_rect(hit) else {
            return;
        };
        let viewport = self.scroll_rect;
        if viewport.w <= 0.0 || viewport.h <= 0.0 || self.scroll_max <= 0.0 {
            return;
        }
        if rect.y < viewport.y {
            self.scroll = (self.scroll - (viewport.y - rect.y) - 12.0).max(0.0);
        } else if rect.y + rect.h > viewport.y + viewport.h {
            let overflow = rect.y + rect.h - (viewport.y + viewport.h);
            self.scroll = (self.scroll + overflow + 12.0).min(self.scroll_max);
        }
    }

    pub fn focus_hit(&mut self, hit: Hit, visible: bool) -> Vec<Effect> {
        if self.hit_disabled_reason(hit).is_some() {
            return Vec::new();
        }
        self.focus = Some(hit);
        self.focus_visible = visible;
        self.ensure_focus_visible();
        vec![Effect::Redraw]
    }

    pub fn restore_focus(&mut self) {
        let restored = self.focus_restore.take();
        let valid = restored.is_some_and(|hit| {
            self.a11y_hits
                .iter()
                .any(|(candidate, _, disabled)| *candidate == hit && !*disabled)
        });
        if valid {
            self.focus = restored;
        } else {
            self.focus = self.focus_order().first().copied();
        }
        self.focus_visible = true;
        self.ensure_focus_visible();
    }

    pub(crate) fn move_focus(&mut self, backwards: bool) -> Vec<Effect> {
        if let Some(menu) = self.context_menu.as_ref() {
            let count = menu.entries.len();
            if count == 0 {
                return vec![Effect::Redraw];
            }
            let current = match self.focus {
                Some(Hit::ContextMenuItem(index)) => index.min(count - 1),
                _ => 0,
            };
            let next = if backwards {
                (current + count - 1) % count
            } else {
                (current + 1) % count
            };
            self.focus = Some(Hit::ContextMenuItem(next));
            self.focus_visible = true;
            return vec![Effect::Redraw];
        }
        if let Some(ModalState::Editor(editor)) = self.modal.as_mut() {
            let field_count = editor.fields.len();
            let order_len = field_count + 2;
            let current = match self.focus {
                Some(Hit::ModalField(index)) if index < field_count => index,
                Some(Hit::ModalCancel) => field_count,
                Some(Hit::ModalConfirm) => field_count + 1,
                _ => 0,
            };
            let next = if backwards {
                (current + order_len - 1) % order_len
            } else {
                (current + 1) % order_len
            };
            if next < field_count {
                editor.focus = next;
                editor.scroll_focus = Some(next);
                self.focus = Some(Hit::ModalField(next));
            } else if next == field_count {
                self.focus = Some(Hit::ModalCancel);
            } else {
                self.focus = Some(Hit::ModalConfirm);
            }
            self.focus_visible = true;
            return vec![Effect::Redraw];
        }
        if let Some(ModalState::ProfileImport(import)) = self.modal.clone() {
            let order: Vec<Hit> = match import.phase {
                crate::profile::ImportPhase::Preview => {
                    vec![
                        Hit::ProfileCancel,
                        Hit::ProfileExportCurrent,
                        Hit::ProfileApply,
                    ]
                }
                crate::profile::ImportPhase::ConfirmRestart => {
                    vec![Hit::ProfileRestartSkip, Hit::ProfileRestartApply]
                }
                crate::profile::ImportPhase::Applying => Vec::new(),
                _ => vec![Hit::ProfileCancel],
            };
            if order.is_empty() {
                return vec![Effect::Redraw];
            }
            let current = self
                .focus
                .and_then(|focus| order.iter().position(|hit| *hit == focus));
            let next = match (current, backwards) {
                (Some(index), false) => (index + 1) % order.len(),
                (Some(index), true) => (index + order.len() - 1) % order.len(),
                (None, false) => 0,
                (None, true) => order.len() - 1,
            };
            self.focus = Some(order[next]);
            self.focus_visible = true;
            return vec![Effect::Redraw];
        }
        if self.modal.is_some() {
            self.focus = if self.focus == Some(Hit::ModalConfirm) {
                Some(Hit::ModalCancel)
            } else {
                Some(Hit::ModalConfirm)
            };
            self.focus_visible = true;
            return vec![Effect::Redraw];
        }
        let order = self.focus_order();
        if order.is_empty() {
            self.focus = None;
            return vec![Effect::Redraw];
        }
        self.focus_visible = true;
        let index = self
            .focus
            .and_then(|hit| order.iter().position(|candidate| *candidate == hit));
        let next = match (index, backwards) {
            (Some(index), false) => (index + 1) % order.len(),
            (Some(index), true) => (index + order.len() - 1) % order.len(),
            (None, false) => 0,
            (None, true) => order.len() - 1,
        };
        self.focus = Some(order[next]);
        self.ensure_focus_visible();
        vec![Effect::Redraw]
    }

    pub fn activate_hit(&mut self, hit: Hit) -> Vec<Effect> {
        if let Hit::ContextMenuItem(index) = hit {
            let entry = self
                .context_menu
                .take()
                .and_then(|menu| menu.entries.get(index).cloned());
            self.focus = None;
            self.focus_visible = false;
            let Some(entry) = entry else {
                return vec![Effect::Redraw];
            };
            return self.activate_hit(entry.hit);
        }
        if let Some(reason) = self.hit_disabled_reason(hit) {
            return self.fail_local(reason);
        }
        self.focus = Some(hit);
        self.focus_visible = true;
        match hit {
            Hit::BrightnessSlider => {
                let Some(value) = self.brightness_value() else {
                    return self.fail_local("brightness value unavailable".into());
                };
                if !self.brightness_dirty() {
                    return vec![Effect::Redraw];
                }
                self.command_effect(UiCommand::Set {
                    path: "image.brightness".into(),
                    value: number(value),
                })
            }
            Hit::GimbalPad => {
                let target = self.gimbal_target.or_else(|| {
                    self.pan
                        .zip(self.tilt)
                        .map(|(pan, tilt)| (round_tenth(pan), round_tenth(tilt)))
                });
                let Some((pan, tilt)) = target else {
                    return vec![Effect::Redraw];
                };
                self.action_command(
                    "gimbal.move",
                    json!({"pan": number(pan as f64), "tilt": number(tilt as f64)}),
                )
            }
            other => self.apply_hit(other),
        }
    }

    pub(crate) fn nudge_brightness(&mut self, direction: f64) -> Vec<Effect> {
        let Some(field) = self.field("image.brightness").cloned() else {
            return vec![Effect::Redraw];
        };
        let (min, max, step) = number_range(&field);
        let current = self.brightness_value().unwrap_or(min);
        let next = snap(current + direction * step, min, max, step);
        self.brightness_draft = Some(next);
        self.last_event = format!("brightness draft {next}");
        vec![Effect::Redraw]
    }

    pub(crate) fn nudge_gimbal(&mut self, dx: f32, dy: f32) -> Vec<Effect> {
        let Some(range) = self.gimbal_range() else {
            return vec![Effect::Redraw];
        };
        let current = self.gimbal_target.or_else(|| {
            self.pan
                .zip(self.tilt)
                .map(|(pan, tilt)| (round_tenth(pan), round_tenth(tilt)))
        });
        let (pan, tilt) = current.unwrap_or((0.0, 0.0));
        let next_pan = (pan + dx).clamp(range.pan_min, range.pan_max);
        let next_tilt = (tilt + dy).clamp(range.tilt_min, range.tilt_max);
        self.gimbal_target = Some((round_tenth(next_pan), round_tenth(next_tilt)));
        vec![Effect::Redraw]
    }

    pub fn press_key(&mut self, key: char) -> Vec<Effect> {
        if self.modal.is_some() {
            return self.char_input(key);
        }
        if key == 'l' || key == 'L' {
            self.dark = !self.dark;
            vec![Effect::ThemeChanged(self.dark), Effect::Redraw]
        } else {
            Vec::new()
        }
    }

    pub(super) fn move_brightness(&mut self, x: f32) {
        let Some(field) = self.field("image.brightness") else {
            return;
        };
        let (min, max, step) = number_range(field);
        let slider = self.brightness_slider;
        let fraction = ((x - (slider.x + 8.0)) / 130.0).clamp(0.0, 1.0);
        let raw = min + f64::from(fraction) * (max - min);
        let value = snap(raw, min, max, step);
        self.brightness_draft = Some(value);
    }

    pub(super) fn gimbal_speeds_at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let range = self.gimbal_range()?;
        let pad = self.gimbal_pad;
        let cx = pad.x + pad.w * 0.5;
        let cy = pad.y + pad.h * 0.5;
        let available = (pad.w * 0.5 - 18.0).max(1.0);
        let pan = range.turn_pan?;
        let tilt = range.turn_tilt?;
        let pan_speed = ((x - cx) / available * pan.1.abs())
            .clamp(pan.0, pan.1)
            .round();
        let tilt_speed = (-(y - cy) / available * tilt.1.abs())
            .clamp(tilt.0, tilt.1)
            .round();
        Some((pan_speed, tilt_speed))
    }

    pub(super) fn turn_command(&mut self, speeds: (f32, f32)) -> Vec<Effect> {
        if self.gimbal_turn_speeds.is_none() {
            return vec![Effect::Redraw];
        }
        if let Some(reason) = self.action_disable_reason("gimbal.turn") {
            return self.fail_local(reason);
        }
        self.command_effect(UiCommand::Act {
        action: "gimbal.turn".into(),
        params: json!({"pan_speed": number(speeds.0 as f64), "tilt_speed": number(speeds.1 as f64)}),
    })
    }

    pub(super) fn stop_gimbal_effects(&mut self) -> Vec<Effect> {
        if let Some(reason) = self.action_disable_reason("gimbal.stop") {
            return self.fail_local(reason);
        }
        self.command_effect(UiCommand::Act {
            action: "gimbal.stop".into(),
            params: json!({}),
        })
    }
}
