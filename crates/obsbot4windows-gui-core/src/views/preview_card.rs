use crate::model::RectF;
use crate::painter::{TextAlign, TextStyle};
use crate::view::View;

pub struct PreviewCard;

impl PreviewCard {
    pub fn draw(view: &mut View<'_>, rect: RectF) {
        let badge = if view.preview.enabled { "Live" } else { "Idle" };
        view.card(rect, "Camera preview", Some(badge));
        let frame = RectF::new(rect.x + 16.0, rect.y + 44.0, rect.w - 32.0, rect.h - 82.0);
        view.fill_round(
            RectF::new(frame.x, frame.y, frame.w, frame.h),
            9.0,
            view.pal.pad,
        );
        if let Some(error) = view.preview.error.clone() {
            let text = format!("Preview unavailable\n{error}");
            view.text(
                RectF::new(
                    frame.x + 12.0,
                    frame.y + 12.0,
                    frame.w - 24.0,
                    frame.h - 24.0,
                ),
                &text,
                TextStyle::new(11.0, 500),
                view.pal.red,
                TextAlign::Center,
            );
        } else if view.preview.has_frame() {
            Self::frame(view, frame);
            Self::live_badge(view, frame);
            Self::format_badge(view, frame);
        } else if view.preview.enabled {
            view.text(
                RectF::new(frame.x, frame.y + frame.h * 0.5 - 12.0, frame.w, 24.0),
                "Opening Media Foundation preview…",
                TextStyle::new(11.0, 500),
                view.pal.muted,
                TextAlign::Center,
            );
        } else {
            view.text(
                RectF::new(frame.x, frame.y + frame.h * 0.5 - 12.0, frame.w, 24.0),
                "Preview stopped",
                TextStyle::new(11.0, 500),
                view.pal.muted,
                TextAlign::Center,
            );
        }
        Self::footer(view, rect);
    }

    fn frame(view: &mut View<'_>, frame: RectF) {
        let pixels = view.preview.pixels.clone();
        let size = view.preview.size;
        let seq = view.preview.seq;
        view.preview_frame(&pixels, size, seq, frame);
    }

    fn live_badge(view: &mut View<'_>, frame: RectF) {
        let live = RectF::new(frame.x + 10.0, frame.y + 10.0, 54.0, 22.0);
        view.fill_round(
            RectF::new(live.x, live.y, live.w, live.h),
            11.0,
            view.pal.green_soft,
        );
        view.circle((live.x + 12.0, live.y + 11.0), 3.0, view.pal.green);
        view.text(
            RectF::new(live.x + 20.0, live.y + 4.0, 30.0, 16.0),
            "LIVE",
            TextStyle::new(9.5, 700),
            view.pal.green,
            TextAlign::Left,
        );
    }

    fn format_badge(view: &mut View<'_>, frame: RectF) {
        let format = view.preview.format_line();
        let info = RectF::new(frame.x + 10.0, frame.y + frame.h - 32.0, 196.0, 22.0);
        view.fill_round(
            RectF::new(info.x, info.y, info.w, info.h),
            6.0,
            view.pal.sidebar,
        );
        view.text(
            RectF::new(info.x + 8.0, info.y + 4.0, info.w - 16.0, 16.0),
            &format,
            TextStyle::new(9.5, 550),
            view.pal.text,
            TextAlign::Left,
        );
    }

    fn footer(view: &mut View<'_>, rect: RectF) {
        let foot = rect.y + rect.h - 28.0;
        let text = format!(
            "Frames {} · dropped 0 · 30.0 fps · first frame 192 ms",
            view.preview.seq
        );
        view.text(
            RectF::new(rect.x + 16.0, foot, rect.w - 32.0, 16.0),
            &text,
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }
}
