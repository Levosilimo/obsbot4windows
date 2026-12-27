use crate::layout::Layout;
use crate::model::{Hit, RectF, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::panels::{PanelKind, section_label};
use crate::theme::{CARD_RADIUS, CONTENT_RIGHT_MARGIN, CONTENT_X, Color};
use crate::view::View;
use crate::views::panel_fields;

pub struct PanelView;

impl PanelView {
    pub fn draw(view: &mut View<'_>, layout: &Layout) {
        let Some(panel) = view.state.panel().cloned() else {
            return;
        };
        let x = CONTENT_X;
        let content_w = layout.content_w;
        view.text(
            RectF::new(x, 12.0, content_w - 140.0, 30.0),
            &panel.label,
            TextStyle::new(21.0, 700),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(x, 42.0, content_w - 230.0, 20.0),
            &abbreviate(&panel.help, 120),
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        let status = if let Some(error) = &view.state.error {
            format!("Error: {}", abbreviate(error, 70))
        } else if let Some(draft) = view.state.last_draft_summary() {
            format!("Draft: {}", abbreviate(&draft, 70))
        } else {
            format!(
                "{} · rev {}",
                view.state.connection_label(),
                view.state
                    .rev
                    .map(|rev| rev.to_string())
                    .unwrap_or_else(|| "—".into())
            )
        };
        let status_color: Color = if view.state.error.is_some() {
            view.pal.red
        } else {
            view.pal.muted
        };
        view.text(
            RectF::new(x + content_w - 340.0, 58.0, 240.0, 18.0),
            &status,
            TextStyle::new(10.0, 500),
            status_color,
            TextAlign::Right,
        );
        let refresh = RectF::new(x + content_w - 94.0, 12.0, 94.0, 28.0);
        view.button(Hit::Refresh, refresh, "Refresh", false);

        let card = RectF::new(
            x,
            86.0,
            content_w,
            (layout.client_h - 86.0 - CONTENT_RIGHT_MARGIN).max(160.0),
        );
        view.fill_round(card, CARD_RADIUS, view.pal.card);
        view.stroke_round(card, CARD_RADIUS, view.pal.border, 1.0);
        let inner = RectF::new(card.x + 14.0, card.y + 12.0, card.w - 28.0, card.h - 24.0);
        view.state.scroll_rect = inner;
        view.push_clip(inner);
        match panel.kind {
            PanelKind::Devices => crate::views::panel_special::devices(view, inner),
            PanelKind::Description => crate::views::panel_special::description(view, inner),
            PanelKind::Diagnostics => crate::views::panel_special::diagnostics(view, inner),
            PanelKind::Overview | PanelKind::Settings => Self::draw_panel_content(view, inner),
        }
        view.pop_clip();
        Self::scroll_bar(view, card, inner);
        if view.state.scroll > view.state.scroll_max {
            view.state.scroll = view.state.scroll_max.max(0.0);
        }
    }

    fn draw_panel_content(view: &mut View<'_>, inner: RectF) {
        let panel = view.state.panel().cloned();
        let Some(panel) = panel else {
            return;
        };
        let heading_x = inner.x + 6.0;
        let row_width = inner.w - 12.0;
        let mut total = 12.0_f32;
        let mut last_section: Option<&str> = None;
        for path in &panel.settings {
            if let Some(label) = section_label(path)
                && last_section != Some(label)
            {
                total += 30.0;
                last_section = Some(label);
            }
            total += view
                .state
                .field(path)
                .map(|field| panel_fields::field_row_height(field, row_width))
                .unwrap_or(66.0);
        }
        if !panel.settings.is_empty() {
            total += 12.0;
        }
        if !panel.actions.is_empty() {
            total += 34.0;
            for name in &panel.actions {
                total += view
                    .state
                    .action(name)
                    .map(panel_fields::action_card_height)
                    .unwrap_or(90.0)
                    + 12.0;
            }
        }
        total += 12.0;
        view.state.scroll_max = (total - inner.h).max(0.0);
        let scroll = view.state.scroll.min(view.state.scroll_max);
        view.state.scroll = scroll;
        let mut y = inner.y + 6.0 - scroll;
        let mut last_section: Option<&str> = None;
        if panel.settings.is_empty() && panel.actions.is_empty() {
            view.text(
                RectF::new(heading_x, y + 10.0, row_width, 22.0),
                match panel.kind {
                    PanelKind::Overview => "Overview actions are available on the overview screen.",
                    _ => "This panel has no described settings or actions.",
                },
                TextStyle::new(11.5, 500),
                view.pal.muted,
                TextAlign::Left,
            );
        }
        for (index, path) in panel.settings.iter().enumerate() {
            if let Some(label) = section_label(path)
                && last_section != Some(label)
            {
                view.text(
                    RectF::new(heading_x, y + 6.0, row_width, 20.0),
                    label,
                    TextStyle::new(11.5, 700),
                    view.pal.accent,
                    TextAlign::Left,
                );
                y += 30.0;
                last_section = Some(label);
            }
            let Some(field) = view.state.field(path).cloned() else {
                continue;
            };
            let height = panel_fields::field_row_height(&field, row_width);
            panel_fields::draw_field_row(
                view,
                index,
                path,
                &field,
                RectF::new(heading_x, y, row_width, height),
            );
            y += height;
        }
        if !panel.settings.is_empty() {
            view.line(
                (heading_x, y),
                (heading_x + row_width, y),
                view.pal.border,
                1.0,
            );
            y += 12.0;
        }
        if !panel.actions.is_empty() {
            view.text(
                RectF::new(heading_x, y + 4.0, row_width, 20.0),
                "Actions",
                TextStyle::new(12.5, 700),
                view.pal.accent,
                TextAlign::Left,
            );
            y += 34.0;
            for (index, name) in panel.actions.iter().enumerate() {
                let Some(action) = view.state.action(name).cloned() else {
                    continue;
                };
                let height = panel_fields::action_card_height(&action);
                panel_fields::draw_action_card(
                    view, index, &action, heading_x, y, row_width, height,
                );
                y += height + 12.0;
            }
        }
        let _ = y;
    }

    fn scroll_bar(view: &mut View<'_>, card: RectF, inner: RectF) {
        if view.state.scroll_max <= 0.0 {
            return;
        }
        let track = RectF::new(card.x + card.w - 10.0, inner.y, 4.0, inner.h);
        view.fill_round(track, 2.0, view.pal.subtle);
        let ratio = (inner.h / (inner.h + view.state.scroll_max)).clamp(0.1, 1.0);
        let thumb_h = (inner.h * ratio).max(24.0);
        let progress = if view.state.scroll_max > 0.0 {
            (view.state.scroll / view.state.scroll_max).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_y = inner.y + (inner.h - thumb_h) * progress;
        view.fill_round(
            RectF::new(track.x, thumb_y, 4.0, thumb_h),
            2.0,
            view.pal.accent,
        );
    }
}
