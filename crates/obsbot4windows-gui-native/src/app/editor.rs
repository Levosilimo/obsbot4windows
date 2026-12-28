use super::*;

impl NativeApp {
    pub fn edit_hwnd(&self) -> Option<HWND> {
        self.edit.hwnd()
    }

    pub fn edit_color(&mut self, hdc: HDC, control: HWND) -> Option<LRESULT> {
        let palette = Palette::for_state(self.state.dark, self.state.high_contrast);
        self.edit.color_edit(hdc, control, palette)
    }

    pub fn sync_edit_overlay(&mut self) {
        let palette = Palette::for_state(self.state.dark, self.state.high_contrast);
        let dark = self.state.dark;
        let (rect, text, search) = if self.state.modal.is_none() && self.state.settings_search_focus
        {
            let rect = self.state.settings_search_rect;
            if rect.w > 0.0 && rect.h > 0.0 && !self.state.settings_query.is_empty() {
                (
                    Some(RectF::new(
                        rect.x + 4.0,
                        rect.y + 3.0,
                        (rect.w - 8.0).max(1.0),
                        (rect.h - 6.0).max(1.0),
                    )),
                    self.state.settings_query.clone(),
                    true,
                )
            } else {
                (None, String::new(), true)
            }
        } else {
            match self.state.editor_focus_view() {
                Some((index, text)) if self.state.editor_focus_index == Some(index) => {
                    (self.state.editor_focus_rect, text, false)
                }
                _ => (None, String::new(), false),
            }
        };
        self.edit.sync(
            self.hwnd,
            rect,
            &text,
            &crate::ime::EditLook {
                scale: self.state.scale,
                search,
                dark,
                palette,
            },
            &mut self.editing_sync,
        );
    }

    pub fn editing_sync_active(&self) -> bool {
        self.editing_sync
    }

    pub fn edit_text_changed(&mut self, text: String) {
        if self.state.modal.is_none() && self.state.settings_search_focus {
            self.state.settings_query = text;
        } else {
            self.state.set_editor_text(text);
        }
        self.request_redraw();
    }

    pub(super) fn sync_a11y(&mut self) {
        let Some(adapter) = self.a11y.as_mut() else {
            return;
        };
        let state = &self.state;
        let events = adapter.update_if_active(|| build_tree_update(state, false));
        if let Some(events) = events {
            events.raise();
        }
    }

    pub fn a11y_focus(&mut self, focused: bool) {
        let Some(adapter) = self.a11y.as_mut() else {
            return;
        };
        if let Some(events) = adapter.update_window_focus_state(focused) {
            events.raise();
        }
    }

    pub fn sync_a11y_actions(&mut self) {
        let actions = {
            let mut queue = crate::sync::lock(&self.a11y_queue);
            std::mem::take(&mut *queue)
        };
        if !actions.is_empty() {
            self.state.set_clock_ms(platform::now_ms());
        }
        let mut effects = Vec::new();
        for (node, action) in actions {
            let Some(hit) = resolve_node_hit(&self.state, node) else {
                continue;
            };
            match action {
                Action::Focus => {
                    effects.extend(self.state.focus_hit(hit, true));
                }
                Action::Click => {
                    if matches!(hit, obsbot4windows_gui_core::model::Hit::ModalField(_)) {
                        effects.extend(self.state.focus_hit(hit, true));
                    } else {
                        effects.extend(self.state.activate_hit(hit));
                    }
                }
                _ => {}
            }
        }
        self.dispatch_effects(&effects);
        self.sync_edit_overlay();
        if self.diagnostics_visible() {
            self.refresh_diagnostics();
        }
        self.sync_a11y();
    }

    pub fn handle_getobject(&mut self, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let adapter = self.a11y.as_mut()?;
        let state = &self.state;
        let mut provider = TreeProvider { state };
        let result = adapter.handle_wm_getobject(wparam, lparam, &mut provider)?;
        Some(result.into())
    }
}
