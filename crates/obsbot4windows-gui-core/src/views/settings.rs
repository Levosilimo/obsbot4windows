use crate::model::{Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::view::View;

pub struct SettingsView;

impl SettingsView {
    pub fn draw(view: &mut View<'_>, rect: RectF) {
        view.card(rect, "Image settings", Some("4 controls"));
        let row_x = rect.x + 16.0;
        let row_w = rect.w - 32.0;
        let row_h = (rect.h - 46.0) / 4.0;
        let mut y = rect.y + 44.0;
        view.line((rect.x, y), (rect.x + rect.w, y), view.pal.border, 1.0);

        Self::brightness_row(view, row_x, y);
        y += row_h;
        view.line((rect.x, y), (rect.x + rect.w, y), view.pal.border, 1.0);
        Self::frame_rate_row(view, row_x, y);
        y += row_h;
        view.line((rect.x, y), (rect.x + rect.w, y), view.pal.border, 1.0);
        Self::auto_zoom_row(view, row_x, y);
        y += row_h;
        view.line((rect.x, y), (rect.x + rect.w, y), view.pal.border, 1.0);
        Self::exposure_row(view, row_x, y);
        let _ = row_w;
    }

    fn row_label(view: &mut View<'_>, x: f32, y: f32, title: &str, detail: &str) {
        view.text(
            RectF::new(x, y + 8.0, 190.0, 20.0),
            title,
            TextStyle::new(12.5, 650),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(x, y + 25.0, 190.0, 18.0),
            detail,
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn brightness_row(view: &mut View<'_>, x: f32, y: f32) {
        let current = view.state.brightness.round() as i32;
        let detail = format!("Current {current} · image.brightness");
        Self::row_label(view, x, y, "Brightness", &detail);
        let track = RectF::new(x + 190.0, y + 25.0, 180.0, 18.0);
        let ty = track.y + 7.0;
        view.fill_round(RectF::new(track.x, ty, 180.0, 4.0), 2.0, view.pal.border);
        let fraction = view.state.brightness / 100.0;
        view.fill_round(
            RectF::new(track.x, ty, 180.0 * fraction, 4.0),
            2.0,
            view.pal.accent,
        );
        let marker_x = track.x + 180.0 * fraction;
        view.circle((marker_x, ty + 2.0), 7.0, view.pal.accent);
        view.circle((marker_x, ty + 2.0), 3.0, view.pal.white);
        let value = RectF::new(x + 390.0, y + 13.0, 52.0, 24.0);
        view.fill_round(
            RectF::new(value.x, value.y, value.w, value.h),
            6.0,
            view.pal.subtle,
        );
        view.stroke_round(
            RectF::new(value.x, value.y, value.w, value.h),
            6.0,
            view.pal.border,
            1.0,
        );
        view.text(
            RectF::new(value.x, value.y + 4.0, value.w, 18.0),
            &format!("{current}"),
            TextStyle::new(11.0, 600),
            view.pal.text,
            TextAlign::Center,
        );
        let apply = RectF::new(x + 450.0, y + 13.0, 70.0, 24.0);
        let dirty = view.state.brightness_dirty;
        view.button(
            Hit::ApplyBrightness,
            apply,
            if dirty { "Apply" } else { "Applied" },
            dirty,
        );
        view.state.brightness_slider = RectF::new(track.x - 8.0, y + 8.0, 196.0, 40.0);
    }

    fn frame_rate_row(view: &mut View<'_>, x: f32, y: f32) {
        Self::row_label(
            view,
            x,
            y,
            "Frame rate",
            "Image · enum · readback settles in 300 ms",
        );
        let mut fx = x + 190.0;
        for (fps, hit) in [(30u32, Hit::Fps30), (60u32, Hit::Fps60)] {
            Self::fps_segment(view, fx, y, fps, hit);
            fx += 86.0;
        }
    }

    fn fps_segment(view: &mut View<'_>, x: f32, y: f32, fps: u32, hit: Hit) {
        let rect = RectF::new(x, y + 13.0, 78.0, 28.0);
        let selected = view.state.frame_rate == fps;
        let hovered = view.is_hover(hit);
        let (bg, border, text) = if selected {
            (view.pal.accent_soft, view.pal.accent, view.pal.accent)
        } else if hovered {
            (view.pal.hover, view.pal.border, view.pal.text)
        } else {
            (view.pal.subtle, view.pal.border, view.pal.muted)
        };
        view.fill_round(RectF::new(rect.x, rect.y, rect.w, rect.h), 7.0, bg);
        view.stroke_round(
            RectF::new(rect.x, rect.y, rect.w, rect.h),
            7.0,
            border,
            if selected { 1.5 } else { 1.0 },
        );
        view.text(
            RectF::new(rect.x, rect.y + 5.0, rect.w, 18.0),
            &format!("{fps} fps"),
            TextStyle::new(11.0, 600),
            text,
            TextAlign::Center,
        );
        view.hit(hit, rect);
    }

    fn auto_zoom_row(view: &mut View<'_>, x: f32, y: f32) {
        Self::row_label(
            view,
            x,
            y,
            "Auto zoom",
            "Framing · toggle · accepted while asleep",
        );
        let toggle = RectF::new(x + 190.0, y + 15.0, 46.0, 24.0);
        let on = view.state.auto_zoom;
        view.fill_round(
            RectF::new(toggle.x, toggle.y, toggle.w, toggle.h),
            12.0,
            if on { view.pal.accent } else { view.pal.border },
        );
        let knob_x = toggle.x + if on { 34.0 } else { 12.0 };
        view.circle((knob_x, toggle.y + 12.0), 8.0, view.pal.white);
        view.text(
            RectF::new(toggle.x + 56.0, y + 18.0, 150.0, 18.0),
            if on { "On · auto framing" } else { "Off" },
            TextStyle::new(10.5, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        view.hit(
            Hit::AutoZoom,
            RectF::new(toggle.x - 6.0, y + 5.0, 220.0, 44.0),
        );
    }

    fn exposure_row(view: &mut View<'_>, x: f32, y: f32) {
        Self::row_label(
            view,
            x,
            y,
            "Exposure time",
            "Exposure · range 200–10000 µs · log2 conversion",
        );
        view.button(
            Hit::ExposureMinus,
            RectF::new(x + 190.0, y + 13.0, 28.0, 28.0),
            "−",
            false,
        );
        let field = RectF::new(x + 226.0, y + 13.0, 118.0, 28.0);
        view.fill_round(
            RectF::new(field.x, field.y, field.w, field.h),
            7.0,
            view.pal.subtle,
        );
        view.stroke_round(
            RectF::new(field.x, field.y, field.w, field.h),
            7.0,
            view.pal.border,
            1.0,
        );
        let exposure = view.state.exposure_us;
        view.text(
            RectF::new(field.x + 10.0, field.y + 5.0, field.w - 20.0, 18.0),
            &format!("{exposure} µs"),
            TextStyle::new(11.0, 600),
            view.pal.text,
            TextAlign::Left,
        );
        view.button(
            Hit::ExposurePlus,
            RectF::new(x + 352.0, y + 13.0, 28.0, 28.0),
            "+",
            false,
        );
        let apply = RectF::new(x + 390.0, y + 13.0, 70.0, 24.0);
        let dirty = view.state.exposure_dirty;
        view.button(
            Hit::ApplyExposure,
            apply,
            if dirty { "Apply" } else { "Applied" },
            dirty,
        );
        view.text(
            RectF::new(x + 470.0, y + 18.0, 100.0, 16.0),
            "7800 µs = 7.8 ms",
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }
}
