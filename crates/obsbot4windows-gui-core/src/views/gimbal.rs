use crate::model::{GimbalMapping, Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::view::View;

pub struct GimbalCard;

impl GimbalCard {
    pub fn draw(view: &mut View<'_>, rect: RectF) {
        view.card(rect, "Gimbal pad", Some("Static"));
        let pan = view.state.pan;
        let tilt = view.state.tilt;
        let readout = format!("pan {pan:+.1}°   tilt {tilt:+.1}°   ·   drag to move");
        view.text(
            RectF::new(rect.x + 16.0, rect.y + 34.0, rect.w - 32.0, 18.0),
            &readout,
            TextStyle::new(10.0, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        let pad_size = 236.0;
        let pad = RectF::new(
            rect.x + (rect.w - pad_size) * 0.5,
            rect.y + 58.0,
            pad_size,
            pad_size,
        );
        view.state.gimbal_pad = pad;
        view.fill_round(RectF::new(pad.x, pad.y, pad.w, pad.h), 14.0, view.pal.pad);
        view.stroke_round(
            RectF::new(pad.x, pad.y, pad.w, pad.h),
            14.0,
            view.pal.border,
            1.0,
        );
        let cx = pad.x + pad.w * 0.5;
        let cy = pad.y + pad.h * 0.5;
        view.line(
            (cx, pad.y + 14.0),
            (cx, pad.y + pad.h - 14.0),
            view.pal.pad_line,
            1.0,
        );
        view.line(
            (pad.x + 14.0, cy),
            (pad.x + pad.w - 14.0, cy),
            view.pal.pad_line,
            1.0,
        );
        view.ring((cx, cy), pad.w * 0.36, view.pal.pad_line, 1.0);
        view.ring((cx, cy), pad.w * 0.18, view.pal.pad_line, 1.0);
        let (mx, my) = GimbalMapping::marker_at(pad, pan, tilt);
        view.line((cx, cy), (mx, my), view.pal.accent, 2.0);
        view.circle((cx, cy), 3.0, view.pal.muted);
        view.ring((mx, my), 11.0, view.pal.accent, 2.0);
        view.circle((mx, my), 5.0, view.pal.accent);
        Self::buttons(view, rect, pad);
    }

    fn buttons(view: &mut View<'_>, rect: RectF, pad: RectF) {
        let button_y = pad.y + pad.h + 10.0;
        view.button(
            Hit::Center,
            RectF::new(rect.x + 16.0, button_y, 90.0, 28.0),
            "Center",
            false,
        );
        view.button(
            Hit::GimbalStop,
            RectF::new(rect.x + 116.0, button_y, 90.0, 28.0),
            "Stop",
            false,
        );
        let hint = RectF::new(rect.x + 216.0, button_y, rect.w - 232.0, 28.0);
        view.fill_round(
            RectF::new(hint.x, hint.y, hint.w, hint.h),
            7.0,
            view.pal.subtle,
        );
        view.text(
            RectF::new(hint.x, hint.y + 5.0, hint.w, 18.0),
            "gimbal.move",
            TextStyle::new(9.5, 600),
            view.pal.muted,
            TextAlign::Center,
        );
    }
}
