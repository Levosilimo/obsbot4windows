use crate::model::{GimbalMapping, Hit, RectF};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::{RADIUS_CARD, RADIUS_CONTROL};
use crate::view::View;

pub struct GimbalCard;

impl GimbalCard {
    pub fn draw(view: &mut View<'_>, rect: RectF) {
        let badge = view.state.tracking_label();
        view.card(rect, "Gimbal pad", Some(&badge));
        let readout = view.state.pose_text();
        view.text(
            RectF::new(rect.x + 16.0, rect.y + 34.0, rect.w - 32.0, 18.0),
            &readout,
            TextStyle::new(10.0, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        let mode_line = if view.state.jog_mode {
            view.state
                .turn_text()
                .unwrap_or_else(|| "jog mode · drag to turn".into())
        } else {
            view.state
                .target_text()
                .unwrap_or_else(|| "drag to move · release to send gimbal.move".into())
        };
        view.text(
            RectF::new(rect.x + 16.0, rect.y + 48.0, rect.w - 32.0, 16.0),
            &mode_line,
            TextStyle::new(9.5, 450),
            if view.state.jog_mode && view.state.turn_text().is_some() {
                view.pal.accent
            } else {
                view.pal.muted
            },
            TextAlign::Left,
        );
        let pad_size = 236.0;
        let pad = RectF::new(
            rect.x + (rect.w - pad_size) * 0.5,
            rect.y + 68.0,
            pad_size,
            pad_size,
        );
        view.state.gimbal_pad = pad;
        let pad_disabled = view.hit_disabled_reason(Hit::GimbalPad).is_some();
        view.a11y_hit(Hit::GimbalPad, pad, pad_disabled);
        view.fill_round(
            RectF::new(pad.x, pad.y, pad.w, pad.h),
            RADIUS_CARD,
            view.pal.pad,
        );
        view.stroke_round(
            RectF::new(pad.x, pad.y, pad.w, pad.h),
            RADIUS_CARD,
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
        let range = view.state.gimbal_range();
        let range_available = range.is_some();
        match range {
            Some(range) => {
                if let (Some(pan), Some(tilt)) = (view.state.pan, view.state.tilt) {
                    let (mx, my) = GimbalMapping::marker_at(pad, pan, tilt, &range);
                    view.line((cx, cy), (mx, my), view.pal.accent, 2.0);
                    view.circle((cx, cy), 3.0, view.pal.muted);
                    view.ring((mx, my), 11.0, view.pal.accent, 2.0);
                    view.circle((mx, my), 5.0, view.pal.accent);
                } else {
                    view.circle((cx, cy), 3.0, view.pal.muted);
                }
                if let Some((pan, tilt)) = view.state.gimbal_target {
                    let (tx, ty) = GimbalMapping::marker_at(pad, pan, tilt, &range);
                    view.ring((tx, ty), 10.0, view.pal.amber, 2.0);
                    view.circle((tx, ty), 3.0, view.pal.amber);
                }
            }
            None => {
                view.text(
                    RectF::new(pad.x + 16.0, cy - 10.0, pad.w - 32.0, 20.0),
                    "Gimbal controls unavailable",
                    TextStyle::new(10.5, 600),
                    view.pal.muted,
                    TextAlign::Center,
                );
            }
        }
        view.focus_ring(Hit::GimbalPad, pad, RADIUS_CARD);
        Self::buttons(view, rect, pad, range_available);
    }

    fn buttons(view: &mut View<'_>, rect: RectF, pad: RectF, range_available: bool) {
        let button_y = pad.y + pad.h + 10.0;
        view.button(
            Hit::Center,
            RectF::new(rect.x + 16.0, button_y, 70.0, 28.0),
            "Center",
            false,
        );
        view.button(
            Hit::GimbalStop,
            RectF::new(rect.x + 94.0, button_y, 70.0, 28.0),
            "Stop",
            false,
        );
        let jog_label = if view.state.jog_mode { "Jog on" } else { "Jog" };
        view.button(
            Hit::JogToggle,
            RectF::new(rect.x + 172.0, button_y, 66.0, 28.0),
            jog_label,
            view.state.jog_mode,
        );
        let hint = RectF::new(rect.x + 246.0, button_y, rect.w - 262.0, 28.0);
        view.fill_round(
            RectF::new(hint.x, hint.y, hint.w, hint.h),
            RADIUS_CONTROL,
            view.pal.subtle,
        );
        let hint_text = if !range_available {
            "no gimbal actions"
        } else if view.state.jog_mode {
            "gimbal.turn / stop"
        } else {
            "gimbal.move"
        };
        view.text(
            RectF::new(hint.x, hint.y + 5.0, hint.w, 18.0),
            hint_text,
            TextStyle::new(9.5, 600),
            view.pal.muted,
            TextAlign::Center,
        );
    }
}
