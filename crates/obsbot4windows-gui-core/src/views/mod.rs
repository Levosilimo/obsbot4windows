pub mod gimbal;
pub mod overview;
pub mod preview_card;
pub mod settings;
pub mod sidebar;

use crate::layout::Layout;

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
    sidebar::Sidebar::draw(view, layout.client_h);
    overview::Overview::draw(view, layout);
    settings::SettingsView::draw(view, layout.settings);
    preview_card::PreviewCard::draw(view, layout.preview);
    gimbal::GimbalCard::draw(view, layout.gimbal);
}
