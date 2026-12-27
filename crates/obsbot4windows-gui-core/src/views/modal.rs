use crate::editor::{EditorState, ModalState};
use crate::layout::Layout;
use crate::model::{Hit, RectF, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::{CARD_RADIUS, Color};
use crate::view::View;

pub struct ModalView;

impl ModalView {
    pub fn draw(view: &mut View<'_>, layout: &Layout) {
        let Some(modal) = view.state.modal.clone() else {
            return;
        };
        let scrim = if view.state.dark {
            Color(0x080A0D)
        } else {
            Color(0xD4D9E1)
        };
        view.fill_round(
            RectF::new(0.0, 0.0, layout.content_w + 244.0, layout.client_h),
            0.0,
            scrim,
        );
        let screen_w = view.state.client_w;
        let screen_h = view.state.client_h;
        match modal {
            ModalState::Confirm {
                title,
                message,
                details,
                confirm_label,
                danger,
                ..
            } => {
                let card_w = 520.0_f32.min(screen_w - 40.0);
                let card_h = 188.0 + details.len() as f32 * 24.0;
                let rect = RectF::new(
                    ((screen_w - card_w) * 0.5).max(10.0),
                    ((screen_h - card_h) * 0.5).max(10.0),
                    card_w,
                    card_h,
                );
                Self::card(view, rect);
                view.text(
                    RectF::new(rect.x + 22.0, rect.y + 18.0, rect.w - 44.0, 26.0),
                    &title,
                    TextStyle::new(16.0, 700),
                    view.pal.text,
                    TextAlign::Left,
                );
                view.text(
                    RectF::new(rect.x + 22.0, rect.y + 50.0, rect.w - 44.0, 22.0),
                    &abbreviate(&message, 100),
                    TextStyle::new(11.5, 500),
                    view.pal.text,
                    TextAlign::Left,
                );
                let mut y = rect.y + 82.0;
                for detail in &details {
                    view.text(
                        RectF::new(rect.x + 22.0, y, rect.w - 44.0, 20.0),
                        &format!("• {detail}"),
                        TextStyle::new(10.5, 500),
                        if danger { view.pal.red } else { view.pal.amber },
                        TextAlign::Left,
                    );
                    y += 24.0;
                }
                let button_y = rect.y + rect.h - 52.0;
                view.button(
                    Hit::ModalCancel,
                    RectF::new(rect.x + 22.0, button_y, 92.0, 30.0),
                    "Cancel",
                    false,
                );
                let confirm_x = rect.x + rect.w - 22.0 - if danger { 132.0 } else { 106.0 };
                view.button(
                    Hit::ModalConfirm,
                    RectF::new(
                        confirm_x,
                        button_y,
                        if danger { 132.0 } else { 106.0 },
                        30.0,
                    ),
                    &confirm_label,
                    true,
                );
            }
            ModalState::Editor(editor) => Self::editor(view, &editor, screen_w, screen_h),
        }
    }

    fn card(view: &mut View<'_>, rect: RectF) {
        view.fill_round(rect, CARD_RADIUS, view.pal.card);
        view.stroke_round(rect, CARD_RADIUS, view.pal.border, 1.5);
    }

    fn editor(view: &mut View<'_>, editor: &EditorState, screen_w: f32, screen_h: f32) {
        let card_w = 560.0_f32.min(screen_w - 40.0);
        let error_h = if editor.error.is_some() { 26.0 } else { 0.0 };
        let hint_h = 24.0;
        let fields_h = editor.fields.len().max(1) as f32 * 58.0;
        let card_h = 96.0 + hint_h + fields_h + error_h + 62.0;
        let rect = RectF::new(
            ((screen_w - card_w) * 0.5).max(10.0),
            ((screen_h - card_h) * 0.5).max(10.0),
            card_w,
            card_h,
        );
        Self::card(view, rect);
        view.text(
            RectF::new(rect.x + 22.0, rect.y + 18.0, rect.w - 44.0, 26.0),
            &abbreviate(&editor.title, 60),
            TextStyle::new(16.0, 700),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(rect.x + 22.0, rect.y + 48.0, rect.w - 44.0, 20.0),
            &abbreviate(&editor.message, 100),
            TextStyle::new(10.5, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        let mut y = rect.y + 78.0;
        view.text(
            RectF::new(rect.x + 22.0, y, rect.w - 44.0, 18.0),
            "Tab switches fields · Enter saves · Escape cancels · Ctrl+V pastes",
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        y += hint_h;
        for (index, field) in editor.fields.iter().enumerate() {
            let focused = index == editor.focus;
            let mut label = field.label.clone();
            if field.optional {
                label.push_str(" (optional, blank omits)");
            }
            if field.nullable {
                label.push_str(" (blank clears)");
            }
            view.text(
                RectF::new(rect.x + 22.0, y, rect.w - 44.0, 18.0),
                &abbreviate(&label, 70),
                TextStyle::new(10.5, 600),
                if focused {
                    view.pal.accent
                } else {
                    view.pal.text
                },
                TextAlign::Left,
            );
            let input = RectF::new(rect.x + 22.0, y + 20.0, rect.w - 44.0, 30.0);
            view.fill_round(input, 7.0, view.pal.subtle);
            view.stroke_round(
                input,
                7.0,
                if focused {
                    view.pal.accent
                } else {
                    view.pal.border
                },
                if focused { 1.5 } else { 1.0 },
            );
            let unit = field
                .unit
                .as_ref()
                .map(|unit| format!(" · {unit}"))
                .unwrap_or_default();
            view.text(
                RectF::new(input.x + 10.0, input.y + 6.0, input.w - 60.0, 18.0),
                &abbreviate(&field.text, 70),
                TextStyle::new(12.0, 600),
                view.pal.text,
                TextAlign::Left,
            );
            if focused {
                let prefix: String = field.text.chars().take(field.caret_chars()).collect();
                let (width, _) = view.measure_text(&prefix, TextStyle::new(12.0, 600));
                let caret_x = (input.x + 11.0 + width).min(input.x + input.w - 10.0);
                view.line(
                    (caret_x, input.y + 6.0),
                    (caret_x, input.y + 24.0),
                    view.pal.accent,
                    1.5,
                );
            }
            if focused {
                view.state.editor_focus_rect = Some(RectF::new(
                    input.x + 4.0,
                    input.y + 3.0,
                    input.w - 8.0,
                    input.h - 6.0,
                ));
                view.focus_ring(Hit::ModalField(index), input, 7.0);
            }
            if !unit.is_empty() && focused {
                view.text(
                    RectF::new(input.x + input.w - 58.0, input.y + 7.0, 50.0, 18.0),
                    &unit,
                    TextStyle::new(9.5, 500),
                    view.pal.muted,
                    TextAlign::Right,
                );
            }
            view.a11y_hit(Hit::ModalField(index), input, false);
            view.hit(Hit::ModalField(index), input);
            y += 58.0;
        }
        if let Some(error) = &editor.error {
            view.text(
                RectF::new(rect.x + 22.0, y + 2.0, rect.w - 44.0, 20.0),
                &abbreviate(error, 100),
                TextStyle::new(10.5, 600),
                view.pal.red,
                TextAlign::Left,
            );
        }
        let button_y = rect.y + rect.h - 50.0;
        view.button(
            Hit::ModalCancel,
            RectF::new(rect.x + 22.0, button_y, 92.0, 30.0),
            "Cancel",
            false,
        );
        view.button(
            Hit::ModalConfirm,
            RectF::new(rect.x + rect.w - 124.0, button_y, 102.0, 30.0),
            "Save",
            true,
        );
    }
}
