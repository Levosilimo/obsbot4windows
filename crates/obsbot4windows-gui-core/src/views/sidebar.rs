use crate::model::{ConnectionState, Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::panels::{NAV_GROUPS, PINNED_PANELS, PanelData};
use crate::theme::{RADIUS_CARD, RADIUS_CONTROL, RADIUS_NONE, SIDEBAR_WIDTH};
use crate::view::View;

pub struct Sidebar;

impl Sidebar {
    pub fn draw(view: &mut View<'_>, height: f32) {
        view.fill_round(
            RectF::new(0.0, 0.0, SIDEBAR_WIDTH, height),
            RADIUS_NONE,
            view.pal.sidebar,
        );
        view.line(
            (SIDEBAR_WIDTH, 0.0),
            (SIDEBAR_WIDTH, height),
            view.pal.border,
            1.0,
        );
        Self::brand(view);
        let panels = view.state.panels.clone();
        let active = view.state.panel_index;
        let row_h = 24.0_f32;
        let header_h = 24.0_f32;
        let gap = 4.0_f32;
        let viewport = RectF::new(0.0, 66.0, SIDEBAR_WIDTH, (height - 108.0 - 66.0).max(40.0));
        let pinned: Vec<(usize, &PanelData)> = PINNED_PANELS
            .iter()
            .filter_map(|id| panels.iter().enumerate().find(|(_, panel)| panel.id == *id))
            .collect();
        let total_h = Self::content_height(
            &panels,
            &pinned,
            &view.state.collapsed_nav_groups,
            row_h,
            header_h,
            gap,
        );
        let max_scroll = (total_h - viewport.h).max(0.0);
        let mut scroll = view.state.sidebar_scroll.clamp(0.0, max_scroll);
        let active_top = Self::active_top(view, &panels, &pinned, active, row_h, header_h, gap);
        if let Some(top) = active_top {
            if top < scroll {
                scroll = top;
            } else if top + row_h > scroll + viewport.h {
                scroll = (top + row_h - viewport.h).min(max_scroll);
            }
        }
        view.state.sidebar_scroll = scroll;
        view.state.sidebar_scroll_max = max_scroll;
        view.state.sidebar_scroll_rect = viewport;
        view.push_clip(viewport);
        let mut y = viewport.y + 4.0 - scroll;
        for (index, panel) in &pinned {
            let visible = y >= viewport.y && y + row_h <= viewport.y + viewport.h;
            Self::item(
                view,
                *index,
                &panel.label,
                panel_glyph(&panel.id),
                y,
                row_h,
                *index == active,
                visible,
            );
            y += row_h;
        }
        y += gap;
        for (group_index, group) in NAV_GROUPS.iter().enumerate() {
            let members: Vec<(usize, &PanelData)> = panels
                .iter()
                .enumerate()
                .filter(|(_, panel)| panel.group == group.id)
                .collect();
            if members.is_empty() {
                continue;
            }
            let open = !view.state.collapsed_nav_groups.contains(group.id);
            let header = RectF::new(10.0, y, 200.0, header_h);
            let hit = Hit::NavGroupToggle(group_index);
            let visible = y >= viewport.y && y + header_h <= viewport.y + viewport.h;
            if visible && view.is_hover(hit) {
                view.fill_round(header, RADIUS_CONTROL, view.pal.hover);
            }
            let chevron = if open { "▾" } else { "▸" };
            view.text(
                RectF::new(20.0, y + 4.0, 180.0, 18.0),
                &format!("{chevron}  {}", group.label),
                TextStyle::new(10.5, 700),
                view.pal.muted,
                TextAlign::Left,
            );
            if visible {
                view.register_hit(hit, header);
            }
            y += header_h;
            if open {
                for (index, panel) in members {
                    let visible = y >= viewport.y && y + row_h <= viewport.y + viewport.h;
                    Self::item(
                        view,
                        index,
                        &panel.label,
                        None,
                        y,
                        row_h,
                        index == active,
                        visible,
                    );
                    y += row_h;
                }
            }
            y += gap;
        }
        view.pop_clip();
        if max_scroll > 0.0 {
            let track = RectF::new(
                SIDEBAR_WIDTH - 8.0,
                viewport.y + 2.0,
                3.0,
                (viewport.h - 4.0).max(0.0),
            );
            view.fill_round(track, RADIUS_NONE, view.pal.subtle);
            let ratio = (viewport.h / (viewport.h + max_scroll)).clamp(0.1, 1.0);
            let thumb_h = (track.h * ratio).max(20.0).min(track.h);
            let thumb_y = track.y + (track.h - thumb_h) * (scroll / max_scroll).clamp(0.0, 1.0);
            view.fill_round(
                RectF::new(track.x, thumb_y, 3.0, thumb_h),
                RADIUS_NONE,
                view.pal.accent,
            );
        }
        Self::device_card(view, height);
        Self::footer_buttons(view, height);
    }

    fn content_height(
        panels: &[PanelData],
        pinned: &[(usize, &PanelData)],
        collapsed: &std::collections::BTreeSet<String>,
        row_h: f32,
        header_h: f32,
        gap: f32,
    ) -> f32 {
        let mut total = pinned.len() as f32 * row_h + gap;
        for group in &NAV_GROUPS {
            let members: Vec<&PanelData> = panels
                .iter()
                .filter(|panel| panel.group == group.id)
                .collect();
            if members.is_empty() {
                continue;
            }
            total += header_h;
            if !collapsed.contains(group.id) {
                total += members.len() as f32 * row_h;
            }
            total += gap;
        }
        total
    }

    fn active_top(
        view: &View<'_>,
        panels: &[PanelData],
        pinned: &[(usize, &PanelData)],
        active: usize,
        row_h: f32,
        header_h: f32,
        gap: f32,
    ) -> Option<f32> {
        let mut y = 0.0_f32;
        for (index, _) in pinned {
            if *index == active {
                return Some(y);
            }
            y += row_h;
        }
        y += gap;
        for group in &NAV_GROUPS {
            let members: Vec<(usize, &PanelData)> = panels
                .iter()
                .enumerate()
                .filter(|(_, panel)| panel.group == group.id)
                .collect();
            if members.is_empty() {
                continue;
            }
            y += header_h;
            if !view.state.collapsed_nav_groups.contains(group.id) {
                for (index, _) in members {
                    if index == active {
                        return Some(y);
                    }
                    y += row_h;
                }
            }
            y += gap;
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn item(
        view: &mut View<'_>,
        index: usize,
        label: &str,
        glyph: Option<&str>,
        y: f32,
        row_h: f32,
        active: bool,
        visible: bool,
    ) {
        let rect = RectF::new(10.0, y, 200.0, row_h);
        let hovered = view.is_hover(Hit::Nav(index));
        if active {
            view.fill_round(rect, RADIUS_CONTROL, view.pal.accent_soft);
        } else if hovered {
            view.fill_round(rect, RADIUS_CONTROL, view.pal.hover);
        }
        let size = (row_h * 0.5).clamp(10.0, 11.5);
        if visible {
            if let Some(glyph) = glyph {
                view.text(
                    RectF::new(22.0, y + (row_h - size * 1.45) * 0.5, 16.0, 18.0),
                    glyph,
                    TextStyle::new(size, 600),
                    if active {
                        view.pal.accent
                    } else {
                        view.pal.muted
                    },
                    TextAlign::Center,
                );
            }
            let text_x = if glyph.is_some() { 42.0 } else { 26.0 };
            view.text(
                RectF::new(
                    text_x,
                    y + (row_h - size * 1.45) * 0.5,
                    SIDEBAR_WIDTH - text_x - 18.0,
                    18.0,
                ),
                label,
                TextStyle::new(size, if active { 650 } else { 450 }),
                if active {
                    view.pal.accent
                } else {
                    view.pal.text
                },
                TextAlign::Left,
            );
            view.register_hit(Hit::Nav(index), rect);
        }
    }

    fn brand(view: &mut View<'_>) {
        view.fill_round(
            RectF::new(18.0, 20.0, 30.0, 30.0),
            RADIUS_CARD,
            view.pal.accent,
        );
        view.text(
            RectF::new(18.0, 24.0, 30.0, 24.0),
            "O",
            TextStyle::new(17.0, 700),
            view.pal.accent_text,
            TextAlign::Center,
        );
        view.text(
            RectF::new(58.0, 20.0, 150.0, 20.0),
            "OBSBOT4Windows",
            TextStyle::new(13.0, 650),
            view.pal.text,
            TextAlign::Left,
        );
        let tagline = "Native UI";
        view.text(
            RectF::new(58.0, 38.0, 150.0, 16.0),
            tagline,
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn device_card(view: &mut View<'_>, height: f32) {
        let top = height - 108.0;
        view.fill_round(
            RectF::new(12.0, top, 196.0, 64.0),
            RADIUS_CARD,
            view.pal.card,
        );
        view.stroke_round(
            RectF::new(12.0, top, 196.0, 64.0),
            RADIUS_CARD,
            view.pal.border,
            1.0,
        );
        let dot = match &view.state.connection {
            ConnectionState::Disconnected(_) => view.pal.red,
            ConnectionState::Connecting => view.pal.amber,
            ConnectionState::Connected if view.state.error.is_some() => view.pal.red,
            ConnectionState::Connected if !view.state.available => view.pal.amber,
            ConnectionState::Connected if view.state.asleep => view.pal.amber,
            ConnectionState::Connected => view.pal.green,
        };
        view.circle((26.0, top + 19.0), 3.5, dot);
        let name = view
            .state
            .device_name()
            .map(str::to_string)
            .unwrap_or_else(|| "No camera".into());
        view.text(
            RectF::new(36.0, top + 10.0, 164.0, 18.0),
            &name,
            TextStyle::new(11.5, 650),
            view.pal.text,
            TextAlign::Left,
        );
        let firmware = view.state.firmware().unwrap_or("—");
        let usb = view.state.usb_id().unwrap_or_else(|| "—".into());
        let facts = format!("Firmware {firmware} · USB {usb}");
        view.text(
            RectF::new(24.0, top + 30.0, 176.0, 16.0),
            &facts,
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        let status = view.state.connection_label().to_string();
        view.text(
            RectF::new(24.0, top + 46.0, 176.0, 16.0),
            &status,
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn footer_buttons(view: &mut View<'_>, height: f32) {
        let y = height - 36.0;
        let theme_rect = RectF::new(12.0, y, 96.0, 26.0);
        let compact_rect = RectF::new(112.0, y, 96.0, 26.0);
        let theme_label = if view.state.dark {
            "Dark theme"
        } else {
            "Light theme"
        };
        Self::footer_button(view, theme_rect, Hit::Theme, theme_label, false);
        let compact_label = if view.state.compact_mode {
            "Full window"
        } else {
            "Compact"
        };
        Self::footer_button(
            view,
            compact_rect,
            Hit::CompactToggle,
            compact_label,
            view.state.compact_mode,
        );
    }

    fn footer_button(view: &mut View<'_>, rect: RectF, hit: Hit, label: &str, active: bool) {
        let hovered = view.is_hover(hit);
        let (bg, text) = if active {
            (view.pal.accent_soft, view.pal.accent)
        } else if hovered {
            (view.pal.hover, view.pal.text)
        } else {
            (view.pal.subtle, view.pal.text)
        };
        view.fill_round(rect, RADIUS_CONTROL, bg);
        view.text(
            RectF::new(rect.x, rect.y + 6.0, rect.w, 18.0),
            label,
            TextStyle::new(10.5, 600),
            text,
            TextAlign::Center,
        );
        view.a11y_hit(hit, rect, false);
        view.focus_ring(hit, rect, RADIUS_CONTROL);
        view.hit(hit, rect);
    }
}

fn panel_glyph(id: &str) -> Option<&'static str> {
    match id {
        "overview" => Some("◉"),
        "preview" => Some("▶"),
        "diagnostics" => Some("⚙"),
        _ => None,
    }
}
