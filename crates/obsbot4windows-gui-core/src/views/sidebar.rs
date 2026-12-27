use crate::model::{Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::SIDEBAR_WIDTH;
use crate::view::View;

const GROUPS: [(&str, &[&str]); 3] = [
    (
        "CONTROL",
        &["Overview", "Image", "Exposure", "Focus", "Framing", "Zoom"],
    ),
    (
        "MOTION",
        &["Tracking", "Gimbal", "Presets", "Views", "Zones", "Hand"],
    ),
    ("DEVICE", &["Audio", "LED", "USB", "Sleep", "Power-on"]),
];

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
        let mut y = 74.0;
        for (header, items) in GROUPS {
            view.text(
                RectF::new(20.0, y, 180.0, 16.0),
                header,
                TextStyle::new(9.5, 700),
                view.pal.muted,
                TextAlign::Left,
            );
            y += 20.0;
            for item in items {
                Self::item(view, item, y);
                y += 26.0;
            }
            y += 6.0;
        }
        Self::device_card(view, height);
        Self::theme_button(view, height);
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
        view.text(
            RectF::new(58.0, 38.0, 150.0, 16.0),
            "Tiny 2 Lite · Native UI",
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn item(view: &mut View<'_>, item: &str, y: f32) {
        let active = item == "Overview";
        if active {
            view.fill_round(RectF::new(10.0, y, 200.0, 25.0), 7.0, view.pal.accent_soft);
        }
        view.text(
            RectF::new(22.0, y + 4.0, 180.0, 20.0),
            item,
            TextStyle::new(12.0, if active { 650 } else { 450 }),
            if active {
                view.pal.accent
            } else {
                view.pal.text
            },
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
        view.circle((26.0, top + 19.0), 3.5, view.pal.green);
        view.text(
            RectF::new(36.0, top + 10.0, 150.0, 18.0),
            "OBSBOT Tiny 2 Lite",
            TextStyle::new(11.5, 650),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(24.0, top + 30.0, 170.0, 16.0),
            "Firmware 6.2.5.3 · USB 3564:fef9",
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        view.text(
            RectF::new(24.0, top + 46.0, 170.0, 16.0),
            "rev 13 · daemon connected",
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
        view.hit(Hit::Theme, rect);
    }
}
