use crate::model::RectF;
use crate::painter::{TextAlign, TextStyle};
use crate::theme::RADIUS_OVERLAY;
use crate::view::View;

pub struct TooltipView;

impl TooltipView {
    pub fn draw(view: &mut View<'_>) {
        let Some(tooltip) = view.state.tooltip.clone() else {
            return;
        };
        if tooltip.text.is_empty() {
            return;
        }
        let style = TextStyle::new(12.0, 500);
        let lines: Vec<&str> = tooltip.text.lines().collect();
        let mut measured = 0.0f32;
        for line in &lines {
            let (width, _) = view.measure_text(line, style);
            measured = measured.max(width);
        }
        let width = (measured + 20.0).clamp(80.0, 380.0);
        let line_height = style.size * 1.45;
        let height = lines.len() as f32 * line_height + 14.0;
        let x = (tooltip.x + 14.0)
            .min((view.state.client_w - width - 8.0).max(8.0))
            .max(8.0);
        let y = (tooltip.y + 18.0)
            .min((view.state.client_h - height - 8.0).max(8.0))
            .max(8.0);
        let rect = RectF::new(x, y, width, height);
        view.fill_round(rect, RADIUS_OVERLAY, view.pal.card);
        view.stroke_round(rect, RADIUS_OVERLAY, view.pal.border, 1.0);
        for (index, line) in lines.iter().enumerate() {
            view.text(
                RectF::new(
                    rect.x + 10.0,
                    rect.y + 7.0 + index as f32 * line_height,
                    width - 20.0,
                    line_height,
                ),
                line,
                style,
                view.pal.text,
                TextAlign::Left,
            );
        }
    }
}
