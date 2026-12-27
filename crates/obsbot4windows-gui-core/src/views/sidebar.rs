use crate::model::{ConnectionState, Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::SIDEBAR_WIDTH;
use crate::view::View;

pub struct Sidebar;

impl Sidebar {
    pub fn draw(view: &mut View<'_>, height: f32) {
        view.fill_round(
            RectF::new(0.0, 0.0, SIDEBAR_WIDTH, height),
            0.0,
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
        let available = (height - 108.0 - 78.0).max(120.0);
        let rows = panels.len().max(1) as f32;
        let headers = 4.0_f32;
        let gap = 5.0_f32;
        let row_h = ((available - headers * 20.0 - gap * headers) / rows).clamp(17.0, 25.0);
        let mut y = 70.0;
        for group in ["CONTROL", "MOTION", "DEVICE", "TOOLS"] {
            let members: Vec<(usize, &crate::panels::PanelData)> = panels
                .iter()
                .enumerate()
                .filter(|(_, panel)| panel.group == group)
                .collect();
            if members.is_empty() {
                continue;
            }
            view.text(
                RectF::new(20.0, y, 180.0, 16.0),
                group,
                TextStyle::new(9.5, 700),
                view.pal.muted,
                TextAlign::Left,
            );
            y += 20.0;
            for (index, panel) in members {
                Self::item(view, index, &panel.label, y, row_h, index == active);
                y += row_h;
            }
            y += gap;
        }
        Self::device_card(view, height);
        Self::theme_button(view, height);
    }

    fn item(view: &mut View<'_>, index: usize, label: &str, y: f32, row_h: f32, active: bool) {
        let rect = RectF::new(10.0, y, 200.0, row_h);
        let hovered = view.is_hover(Hit::Nav(index));
        if active {
            view.fill_round(rect, 7.0, view.pal.accent_soft);
        } else if hovered {
            view.fill_round(rect, 7.0, view.pal.hover);
        }
        let size = (row_h * 0.5).clamp(10.0, 12.0);
        view.text(
            RectF::new(22.0, y + (row_h - size * 1.45) * 0.5, 180.0, 20.0),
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

    fn brand(view: &mut View<'_>) {
        view.fill_round(RectF::new(18.0, 20.0, 30.0, 30.0), 9.0, view.pal.accent);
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
        let tagline = match view.state.device_model() {
            Some(model) => format!("{model} · Native UI"),
            None => "Native UI".into(),
        };
        view.text(
            RectF::new(58.0, 38.0, 150.0, 16.0),
            &tagline,
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn device_card(view: &mut View<'_>, height: f32) {
        let top = height - 108.0;
        view.fill_round(RectF::new(12.0, top, 196.0, 64.0), 10.0, view.pal.card);
        view.stroke_round(
            RectF::new(12.0, top, 196.0, 64.0),
            10.0,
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
        let rev = view
            .state
            .rev
            .map(|rev| format!("rev {rev}"))
            .unwrap_or_else(|| "rev —".into());
        let status = format!("{rev} · {}", view.state.connection_label());
        view.text(
            RectF::new(24.0, top + 46.0, 176.0, 16.0),
            &status,
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn theme_button(view: &mut View<'_>, height: f32) {
        let rect = RectF::new(12.0, height - 36.0, 196.0, 26.0);
        let hovered = view.is_hover(Hit::Theme);
        let bg = if hovered {
            view.pal.hover
        } else {
            view.pal.subtle
        };
        view.fill_round(RectF::new(rect.x, rect.y, rect.w, rect.h), 8.0, bg);
        let label = if view.state.dark {
            "Theme: Dark"
        } else {
            "Theme: Light"
        };
        view.text(
            RectF::new(rect.x + 12.0, rect.y + 5.0, 140.0, 18.0),
            label,
            TextStyle::new(11.0, 600),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(rect.x + rect.w - 34.0, rect.y + 5.0, 22.0, 18.0),
            "L",
            TextStyle::new(10.5, 600),
            view.pal.muted,
            TextAlign::Right,
        );
        view.a11y_hit(Hit::Theme, rect, false);
        view.focus_ring(Hit::Theme, rect, 8.0);
        view.hit(Hit::Theme, rect);
    }
}
