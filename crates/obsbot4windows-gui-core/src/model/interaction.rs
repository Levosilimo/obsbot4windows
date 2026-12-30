use super::*;

impl State {
    pub fn pointer_move(&mut self, x: f32, y: f32) -> Vec<Effect> {
        self.pointer = (x, y);
        if self.drag.is_some() || self.modal.is_some() || self.context_menu.is_some() {
            self.tooltip = None;
        }
        match self.drag {
            Some(Drag::Gimbal) => {
                if self.jog_mode {
                    if let Some(speeds) = self.gimbal_speeds_at(x, y) {
                        let changed = self.gimbal_turn_speeds.is_none_or(|(p, t)| {
                            (p - speeds.0).abs() > 0.4 || (t - speeds.1).abs() > 0.4
                        });
                        self.gimbal_turn_speeds = Some(speeds);
                        if changed && self.gimbal_turn_speeds != self.last_turn_speeds {
                            self.last_turn_speeds = Some(speeds);
                            return self.turn_command(speeds);
                        }
                    }
                } else if let Some(range) = self.gimbal_range() {
                    let (pan, tilt) = GimbalMapping::pan_tilt_at(self.gimbal_pad, x, y, &range);
                    self.gimbal_target = Some((round_tenth(pan), round_tenth(tilt)));
                }
            }
            Some(Drag::Brightness) => self.move_brightness(x),
            Some(Drag::Overlay) => self.overlay_pointer_move(x, y),
            None => {
                let next = self.hit_at(x, y, true);
                if next != self.hover {
                    self.hover = next;
                    self.hover_since = None;
                    self.tooltip = None;
                }
            }
        }
        vec![Effect::Redraw]
    }

    pub fn pointer_move_at(&mut self, x: f32, y: f32, now_ms: u64) -> Vec<Effect> {
        let effects = self.pointer_move(x, y);
        if self.drag.is_none()
            && self.modal.is_none()
            && self.context_menu.is_none()
            && self.hover.is_some()
            && self.hover_since.is_none()
        {
            self.hover_since = Some(now_ms);
        }
        effects
    }

    pub fn pointer_double_click(&mut self, x: f32, y: f32) -> Vec<Effect> {
        if !self.brightness_slider.contains(x, y) {
            return Vec::new();
        }
        if let Some(reason) = self.field_disable_reason("image.brightness") {
            return self.fail_local(reason);
        }
        let default = self
            .description
            .as_ref()
            .and_then(|description| description.settings.get("image.brightness"))
            .and_then(|setting| setting.default.as_ref())
            .and_then(Value::as_f64);
        let Some(default) = default else {
            self.last_event = "brightness has no reported default".into();
            return vec![Effect::Redraw];
        };
        if self
            .brightness_actual()
            .is_some_and(|actual| (actual - default).abs() < 1e-9)
            && self.brightness_draft.is_none()
        {
            self.last_event = format!("brightness already at default {default}");
            return vec![Effect::Redraw];
        }
        self.brightness_draft = Some(default);
        self.last_event = format!("reset brightness to default {default}");
        self.command_effect(UiCommand::Set {
            path: "image.brightness".into(),
            value: number(default),
        })
    }

    pub fn tooltip_tick(&mut self, now_ms: u64) -> Vec<Effect> {
        if self.drag.is_some() || self.context_menu.is_some() {
            self.tooltip = None;
            return vec![Effect::Redraw];
        }
        let Some(hit) = self.hover else {
            self.tooltip = None;
            return vec![Effect::Redraw];
        };
        if self.hover_since.is_none_or(|since| now_ms < since + 650) {
            return Vec::new();
        }
        let text = crate::a11y::hit_tooltip(self, hit);
        if text.is_empty() {
            self.tooltip = None;
            return vec![Effect::Redraw];
        }
        let (x, y) = self.pointer;
        self.tooltip = Some(TooltipView { text, x, y });
        vec![Effect::Redraw]
    }

    pub(crate) fn hide_tooltip(&mut self) {
        self.tooltip = None;
        self.hover_since = None;
        if let Some(hit) = self.hover {
            let _ = hit;
        }
    }

    pub(crate) fn close_context_menu(&mut self) -> Vec<Effect> {
        if self.context_menu.is_some() {
            self.context_menu = None;
            self.focus = None;
            self.focus_visible = false;
            return vec![Effect::Redraw];
        }
        Vec::new()
    }

    fn hit_at(&self, x: f32, y: f32, include_disabled: bool) -> Option<Hit> {
        if !self.a11y_hits.is_empty() {
            return self
                .a11y_hits
                .iter()
                .rev()
                .find(|(_, rect, disabled)| (include_disabled || !*disabled) && rect.contains(x, y))
                .map(|(hit, _, _)| *hit);
        }
        self.hits
            .iter()
            .rev()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(hit, _)| *hit)
    }

    pub fn pointer_right_down(&mut self, x: f32, y: f32) -> Vec<Effect> {
        self.hide_tooltip();
        if self.modal.is_some() {
            return self.close_context_menu();
        }
        self.pointer = (x, y);
        let Some(hit) = self.hit_at(x, y, false) else {
            return self.close_context_menu();
        };
        if matches!(hit, Hit::ContextMenuItem(_)) {
            return self.close_context_menu();
        }
        let entries = self.context_entries(hit);
        if entries.is_empty() {
            return self.close_context_menu();
        }
        let menu_x = x.min((self.client_w - 280.0).max(12.0)).max(12.0);
        let menu_y = y
            .min((self.client_h - 40.0 - entries.len() as f32 * 30.0).max(12.0))
            .max(12.0);
        self.context_menu = Some(ContextMenuState {
            target: hit,
            x: menu_x,
            y: menu_y,
            entries,
        });
        self.focus = Some(Hit::ContextMenuItem(0));
        self.focus_visible = true;
        vec![Effect::Redraw]
    }

    fn context_entries(&self, target: Hit) -> Vec<ContextEntry> {
        let candidates: Vec<Hit> = match target {
            Hit::FieldToggle(index)
            | Hit::FieldChoice(index, _)
            | Hit::FieldStep(index, _)
            | Hit::FieldEdit(index)
            | Hit::FieldApply(index)
            | Hit::FieldClear(index) => self
                .hits
                .iter()
                .map(|(hit, _)| *hit)
                .filter(|hit| match hit {
                    Hit::FieldToggle(other)
                    | Hit::FieldChoice(other, _)
                    | Hit::FieldStep(other, _)
                    | Hit::FieldEdit(other)
                    | Hit::FieldApply(other)
                    | Hit::FieldClear(other) => *other == index,
                    _ => false,
                })
                .collect(),
            Hit::ActionRun(index)
            | Hit::ActionChoice(index, _, _)
            | Hit::ActionParamEdit(index, _)
            | Hit::ActionParamStep(index, _, _)
            | Hit::ActionParamClear(index, _) => self
                .hits
                .iter()
                .map(|(hit, _)| *hit)
                .filter(|hit| match hit {
                    Hit::ActionRun(other)
                    | Hit::ActionChoice(other, _, _)
                    | Hit::ActionParamEdit(other, _)
                    | Hit::ActionParamStep(other, _, _)
                    | Hit::ActionParamClear(other, _) => *other == index,
                    _ => false,
                })
                .collect(),
            Hit::GimbalPad => vec![Hit::Center, Hit::GimbalStop, Hit::JogToggle, Hit::GimbalPad],
            Hit::BrightnessSlider => vec![Hit::BrightnessSlider, Hit::ApplyBrightness],
            Hit::PreviewStart | Hit::PreviewStop | Hit::PreviewSnapshot => {
                vec![Hit::PreviewStart, Hit::PreviewStop, Hit::PreviewSnapshot]
            }
            Hit::DiagnosticsAutostart | Hit::DiagnosticsCopyReport | Hit::DiagnosticsCopyLog => {
                vec![
                    Hit::DiagnosticsAutostart,
                    Hit::DiagnosticsCopyReport,
                    Hit::DiagnosticsCopyLog,
                ]
            }
            other => vec![other],
        };
        let mut entries: Vec<ContextEntry> = Vec::new();
        let mut ordered = candidates;
        if !ordered.contains(&target) {
            ordered.insert(0, target);
        }
        for hit in ordered {
            if self.hit_disabled_reason(hit).is_some() {
                continue;
            }
            let label = crate::a11y::hit_name(self, hit);
            if label.is_empty() || entries.iter().any(|entry| entry.label == label) {
                continue;
            }
            entries.push(ContextEntry { label, hit });
        }
        entries
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> Vec<Effect> {
        self.pointer = (x, y);
        self.hide_tooltip();
        self.settings_search_focus = false;
        self.focus_visible = false;
        if self.context_menu.is_some() {
            let clicked = self
                .hits
                .iter()
                .rev()
                .find(|(hit, rect)| matches!(hit, Hit::ContextMenuItem(_)) && rect.contains(x, y))
                .map(|(hit, _)| *hit);
            return match clicked {
                Some(hit) => self.activate_hit(hit),
                None => self.close_context_menu(),
            };
        }
        if self.modal.is_some() {
            let clicked = self
                .hits
                .iter()
                .rev()
                .find(|(hit, rect)| {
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
                    ) && rect.contains(x, y)
                })
                .map(|(hit, _)| *hit);
            return match clicked {
                Some(hit) => {
                    self.focus = Some(hit);
                    self.apply_panel_hit(hit)
                }
                None => vec![Effect::Redraw],
            };
        }
        if self.gimbal_pad.contains(x, y) && !matches!(self.drag, Some(Drag::Gimbal)) {
            if self.jog_mode {
                if let Some(reason) = self.action_disable_reason("gimbal.turn") {
                    return self.fail_local(reason);
                }
                if let Some(speeds) = self.gimbal_speeds_at(x, y) {
                    self.drag = Some(Drag::Gimbal);
                    self.focus = Some(Hit::GimbalPad);
                    self.gimbal_turn_speeds = Some(speeds);
                    self.last_turn_speeds = Some(speeds);
                    return self.turn_command(speeds);
                }
            } else {
                if let Some(reason) = self.action_disable_reason("gimbal.move") {
                    return self.fail_local(reason);
                }
                if let Some(range) = self.gimbal_range() {
                    self.drag = Some(Drag::Gimbal);
                    self.focus = Some(Hit::GimbalPad);
                    let (pan, tilt) = GimbalMapping::pan_tilt_at(self.gimbal_pad, x, y, &range);
                    self.gimbal_target = Some((round_tenth(pan), round_tenth(tilt)));
                    return vec![Effect::Redraw];
                }
            }
        }
        if self.brightness_slider.contains(x, y) && self.drag != Some(Drag::Gimbal) {
            if let Some(reason) = self.field_disable_reason("image.brightness") {
                return self.fail_local(reason);
            }
            self.drag = Some(Drag::Brightness);
            self.focus = Some(Hit::BrightnessSlider);
            self.move_brightness(x);
            return vec![Effect::Redraw];
        }
        let clicked = self
            .hits
            .iter()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(hit, _)| *hit);
        if let Some(Hit::OverlayGrip(handle)) = clicked {
            self.focus = Some(clicked.unwrap_or(Hit::OverlayToggle));
            return self.overlay_handle_down(handle, x, y);
        }
        match clicked {
            Some(hit) => {
                self.focus = Some(hit);
                self.apply_hit(hit)
            }
            None => {
                self.focus = None;
                vec![Effect::Redraw]
            }
        }
    }

    pub fn pointer_up(&mut self) -> Vec<Effect> {
        let effects = match (self.drag, self.jog_mode) {
            (Some(Drag::Gimbal), true) => {
                self.gimbal_turn_speeds = None;
                self.last_turn_speeds = None;
                self.stop_gimbal_effects()
            }
            (Some(Drag::Overlay), _) => self.overlay_pointer_up(),
            (Some(Drag::Gimbal), false) => match self.gimbal_target {
                Some((pan, tilt)) => {
                    if let Some(reason) = self.action_disable_reason("gimbal.move") {
                        self.fail_local(reason)
                    } else {
                        self.command_effect(UiCommand::Act {
                            action: "gimbal.move".into(),
                            params: json!({"pan": number(pan as f64), "tilt": number(tilt as f64)}),
                        })
                    }
                }
                None => vec![Effect::Redraw],
            },
            _ => vec![Effect::Redraw],
        };
        self.drag = None;
        self.gimbal_target = None;
        self.gimbal_turn_speeds = None;
        effects
    }
}
