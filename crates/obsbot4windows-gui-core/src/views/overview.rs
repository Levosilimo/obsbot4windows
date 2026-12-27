use crate::layout::Layout;
use crate::model::{Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::CONTENT_X;
use crate::view::View;

pub struct Overview;

impl Overview {
    pub fn draw(view: &mut View<'_>, layout: &Layout) {
        Self::header(view, layout);
        Self::health(view, layout.health);
        Self::quick(view, layout.quick);
    }

    fn header(view: &mut View<'_>, layout: &Layout) {
        let x = CONTENT_X;
        let content_w = layout.content_w;
        view.text(
            RectF::new(x, 12.0, 400.0, 30.0),
            "Overview",
            TextStyle::new(21.0, 700),
            view.pal.text,
            TextAlign::Left,
        );
        let refresh = RectF::new(x + content_w - 102.0, 14.0, 102.0, 28.0);
        view.button(Hit::Refresh, refresh, "Refresh state", false);

        let strip = RectF::new(x, 50.0, content_w, 42.0);
        view.fill_round(
            RectF::new(strip.x, strip.y, strip.w, strip.h),
            10.0,
            view.pal.card,
        );
        view.stroke_round(
            RectF::new(strip.x, strip.y, strip.w, strip.h),
            10.0,
            view.pal.border,
            1.0,
        );
        let mut cursor = strip.x + 14.0;
        view.pill(
            RectF::new(cursor, strip.y + 9.0, 92.0, 24.0),
            "Connected",
            view.pal.green,
            Some(view.pal.green),
        );
        cursor += 100.0;
        let asleep = view.state.asleep;
        if asleep {
            view.pill(
                RectF::new(cursor, strip.y + 9.0, 78.0, 24.0),
                "Asleep",
                view.pal.amber,
                None,
            );
            cursor += 86.0;
        } else {
            view.pill(
                RectF::new(cursor, strip.y + 9.0, 66.0, 24.0),
                "Awake",
                view.pal.text,
                None,
            );
            cursor += 74.0;
        }
        view.pill(
            RectF::new(cursor, strip.y + 9.0, 102.0, 24.0),
            "Not streaming",
            view.pal.muted,
            None,
        );
        cursor += 110.0;
        view.pill(
            RectF::new(cursor, strip.y + 9.0, 58.0, 24.0),
            "rev 13",
            view.pal.muted,
            None,
        );
        let event = format!("Last event {}", view.state.last_event);
        let live = if view.preview.has_frame() {
            "preview live"
        } else {
            "preview starting"
        };
        let right = format!("{live} · {event}");
        let (measured, _) = view.measure_text(&right, TextStyle::new(10.0, 500));
        let rw = measured.max(140.0);
        view.text(
            RectF::new(strip.x + strip.w - rw - 14.0, strip.y + 11.0, rw, 20.0),
            &right,
            TextStyle::new(10.0, 500),
            view.pal.muted,
            TextAlign::Right,
        );
    }

    fn health(view: &mut View<'_>, rect: RectF) {
        view.card(rect, "Camera health", None);
        let rows = if view.state.asleep {
            vec![
                (
                    "Camera asleep",
                    "Wake it before changing settings — writes are ignored while asleep.",
                    view.pal.amber,
                ),
                (
                    "Firmware 6.2.5.3",
                    "OBSBOT Tiny 2 Lite · USB 3564:fef9",
                    view.pal.accent,
                ),
                (
                    "Preview paused",
                    "Preview does not auto-open while the camera sleeps.",
                    view.pal.muted,
                ),
            ]
        } else {
            vec![
                (
                    "Camera ready",
                    "Awake, not streaming and no pending writes.",
                    view.pal.green,
                ),
                (
                    "Firmware 6.2.5.3",
                    "OBSBOT Tiny 2 Lite · USB 3564:fef9",
                    view.pal.accent,
                ),
                (
                    "Preview live",
                    "640×480 · 30 fps · YUY2 · host delivery healthy",
                    view.pal.accent,
                ),
            ]
        };
        let mut y = rect.y + 44.0;
        for (title, detail, dot) in rows {
            view.circle((rect.x + 21.0, y + 7.0), 3.5, dot);
            view.text(
                RectF::new(rect.x + 32.0, y - 3.0, rect.w - 48.0, 20.0),
                title,
                TextStyle::new(12.5, 650),
                view.pal.text,
                TextAlign::Left,
            );
            view.text(
                RectF::new(rect.x + 32.0, y + 15.0, rect.w - 48.0, 20.0),
                detail,
                TextStyle::new(10.5, 450),
                view.pal.muted,
                TextAlign::Left,
            );
            y += 36.0;
        }
    }

    fn quick(view: &mut View<'_>, rect: RectF) {
        view.card(rect, "Quick controls", None);
        let mut x = rect.x + 16.0;
        let y = rect.y + 44.0;
        let asleep = view.state.asleep;
        let tracking = view.state.tracking;
        view.button(
            Hit::Sleep,
            RectF::new(x, y, if asleep { 112.0 } else { 110.0 }, 30.0),
            if asleep {
                "Wake camera"
            } else {
                "Sleep camera"
            },
            asleep,
        );
        x += 118.0;
        view.button(
            Hit::StopTracking,
            RectF::new(x, y, 110.0, 30.0),
            if tracking == 2 {
                "Tracking off"
            } else {
                "Stop tracking"
            },
            false,
        );
        x += 118.0;
        view.button(
            Hit::OpenPreview,
            RectF::new(x, y, 110.0, 30.0),
            "Open preview",
            false,
        );
        x += 118.0;
        view.button(
            Hit::OpenGimbal,
            RectF::new(x, y, 122.0, 30.0),
            "Open gimbal pad",
            false,
        );

        let cy = rect.y + 88.0;
        view.text(
            RectF::new(rect.x + 16.0, cy + 4.0, 110.0, 18.0),
            "Tracking mode",
            TextStyle::new(11.0, 650),
            view.pal.text,
            TextAlign::Left,
        );
        let modes = ["Normal", "Hand", "Static"];
        let mut sx = rect.x + 128.0;
        for (index, mode) in modes.iter().enumerate() {
            Self::mode(view, sx, cy, mode, tracking == index as u8);
            sx += 88.0;
        }
        view.text(
            RectF::new(rect.x + 16.0, cy + 30.0, rect.w - 32.0, 16.0),
            "Tracking mode readback: live from describe · static stops all tracking",
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn mode(view: &mut View<'_>, x: f32, y: f32, mode: &str, selected: bool) {
        let rect = RectF::new(x, y, 82.0, 26.0);
        let background = if selected {
            view.pal.accent_soft
        } else {
            view.pal.subtle
        };
        let border = if selected {
            view.pal.accent
        } else {
            view.pal.border
        };
        let text = if selected {
            view.pal.accent
        } else {
            view.pal.muted
        };
        view.fill_round(RectF::new(rect.x, rect.y, rect.w, rect.h), 7.0, background);
        view.stroke_round(RectF::new(rect.x, rect.y, rect.w, rect.h), 7.0, border, 1.0);
        view.text(
            RectF::new(rect.x, rect.y + 5.0, rect.w, 18.0),
            mode,
            TextStyle::new(11.0, 600),
            text,
            TextAlign::Center,
        );
    }
}
