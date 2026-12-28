pub mod context_menu;
pub mod gimbal;
pub mod modal;
pub mod overview;
pub mod panel;
pub mod panel_fields;
pub mod panel_special;
pub mod preview_card;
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
    sidebar::Sidebar::draw(view, layout.client_h);
    let kind = view
        .state
        .panel()
        .map(|panel| panel.kind)
        .unwrap_or(PanelKind::Overview);
    match kind {
        PanelKind::Overview => {
            overview::Overview::draw(view, layout);
            settings::SettingsView::draw(view, layout.settings);
            preview_card::PreviewCard::draw(view, layout.preview);
            gimbal::GimbalCard::draw(view, layout.gimbal);
        }
        _ => panel::PanelView::draw(view, layout),
    }
    modal::ModalView::draw(view, layout);
    context_menu::ContextMenuView::draw(view);
    tooltip::TooltipView::draw(view);
}
