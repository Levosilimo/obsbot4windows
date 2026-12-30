pub mod context_menu;
pub mod gimbal;
pub mod modal;
pub mod overview;
pub mod panel;
pub mod panel_fields;
pub mod panel_special;
pub mod preview_card;
pub mod preview_dock;
pub mod settings;
pub mod sidebar;
pub mod tooltip;

use crate::layout::Layout;
use crate::panels::PanelKind;

pub fn label_for_mode(mode: &str) -> String {
    let text = mode.replace('_', " ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}
use crate::view::View;

pub fn draw_views(view: &mut View<'_>, layout: &Layout) {
    view.state.hits.clear();
    view.state.a11y_hits.clear();
    view.state.editor_focus_rect = None;
    view.state.editor_focus_index = None;
    view.state.scroll_rect = crate::model::RectF::default();
    view.state.gimbal_pad = crate::model::RectF::default();
    view.state.brightness_slider = crate::model::RectF::default();
    sidebar::Sidebar::draw(view, layout.client_h);
    let kind = view
        .state
        .panel()
        .map(|panel| panel.kind)
        .unwrap_or(PanelKind::Overview);
    match kind {
        PanelKind::Overview => {
            let scroll_max = (layout.content_h - layout.content.h).max(0.0);
            view.state.scroll_rect = layout.content;
            view.state.scroll_max = scroll_max;
            let scroll = view.state.scroll.clamp(0.0, scroll_max);
            view.state.scroll = scroll;
            overview::Overview::draw_header(view, layout);
            view.push_clip(layout.content);
            let scrolled = layout.scrolled(scroll);
            overview::Overview::draw_cards(view, &scrolled);
            settings::SettingsView::draw(view, scrolled.settings);
            view.pop_clip();
            draw_scroll_bar(view, layout.content, scroll_max, scroll);
        }
        PanelKind::Preview => preview_card::PreviewWorkspace::draw(view, layout),
        _ => panel::PanelView::draw(view, layout),
    }
    if layout.preview_dock.is_some() {
        preview_dock::PreviewDock::draw(view, layout);
    }
    modal::ModalView::draw(view, layout);
    context_menu::ContextMenuView::draw(view);
    tooltip::TooltipView::draw(view);
}

fn draw_scroll_bar(view: &mut View<'_>, viewport: crate::model::RectF, max: f32, scroll: f32) {
    if max <= 0.0 || viewport.h <= 0.0 {
        return;
    }
    let track = crate::model::RectF::new(
        viewport.x + viewport.w - 6.0,
        viewport.y + 2.0,
        4.0,
        (viewport.h - 4.0).max(0.0),
    );
    view.fill_round(track, crate::theme::RADIUS_CONTROL, view.pal.subtle);
    let ratio = (viewport.h / (viewport.h + max)).clamp(0.1, 1.0);
    let thumb_h = (track.h * ratio).max(24.0).min(track.h);
    let progress = (scroll / max).clamp(0.0, 1.0);
    let thumb_y = track.y + (track.h - thumb_h) * progress;
    view.fill_round(
        crate::model::RectF::new(track.x, thumb_y, 4.0, thumb_h),
        crate::theme::RADIUS_CONTROL,
        view.pal.accent,
    );
}
