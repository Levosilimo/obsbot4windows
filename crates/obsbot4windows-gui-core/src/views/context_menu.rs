use crate::model::{Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::{RADIUS_CONTROL, RADIUS_OVERLAY};
use crate::view::View;

pub struct ContextMenuView;

impl ContextMenuView {
    pub fn draw(view: &mut View<'_>) {
        let Some(menu) = view.state.context_menu.clone() else {
            return;
        };
        if menu.entries.is_empty() {
            return;
        }
        let style = TextStyle::new(12.5, 500);
        let item_height = 30.0;
        let mut width: f32 = 180.0;
        for entry in &menu.entries {
            let (measured, _) = view.measure_text(&entry.label, style);
            width = width.max(measured + 28.0);
        }
        let width = width.min(view.state.client_w - 16.0);
        let height = menu.entries.len() as f32 * item_height + 10.0;
        let x = menu
            .x
            .min((view.state.client_w - width - 8.0).max(8.0))
            .max(8.0);
        let y = menu
            .y
            .min((view.state.client_h - height - 8.0).max(8.0))
            .max(8.0);
        let panel = RectF::new(x, y, width, height);
        view.fill_round(panel, RADIUS_OVERLAY, view.pal.card);
        view.stroke_round(panel, RADIUS_OVERLAY, view.pal.border, 1.0);
        let focus_visible = view.state.focus_visible;
        for (index, entry) in menu.entries.iter().enumerate() {
            let row = RectF::new(
                panel.x + 5.0,
                panel.y + 5.0 + index as f32 * item_height,
                panel.w - 10.0,
                item_height,
            );
            let hit = Hit::ContextMenuItem(index);
            let focused = view.state.focus == Some(hit) && focus_visible;
            if focused || view.state.hover == Some(hit) {
                view.fill_round(row, RADIUS_CONTROL, view.pal.hover);
            }
            view.text(
                RectF::new(row.x + 9.0, row.y + 7.0, row.w - 18.0, row.h - 14.0),
                &entry.label,
                style,
                view.pal.text,
                TextAlign::Left,
            );
            view.register_hit(hit, row);
        }
    }
}
