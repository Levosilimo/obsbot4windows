use crate::binding::FieldView;
use crate::model::{Hit, RectF, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::theme::{RADIUS_CONTROL, TOGGLE_RADIUS};
use crate::view::View;

pub struct SettingsView;

impl SettingsView {
    pub fn draw(view: &mut View<'_>, rect: RectF) {
        view.card(rect, "Quick settings", Some("4 rows"));
        let row_x = rect.x + 16.0;
        let row_h = (rect.h - 46.0) / 4.0;
        let label_w = (rect.w - 32.0).max(80.0);
        let show_detail = row_h >= 62.0;
        let mut y = rect.y + 44.0;
        view.line((rect.x, y), (rect.x + rect.w, y), view.pal.border, 1.0);
        Self::brightness_row(view, row_x, y, label_w, show_detail);
        y += row_h;
        view.line((rect.x, y), (rect.x + rect.w, y), view.pal.border, 1.0);
        Self::frame_rate_row(view, row_x, y, label_w, show_detail);
        y += row_h;
        view.line((rect.x, y), (rect.x + rect.w, y), view.pal.border, 1.0);
        Self::auto_zoom_row(view, row_x, y, label_w, show_detail);
        y += row_h;
        view.line((rect.x, y), (rect.x + rect.w, y), view.pal.border, 1.0);
        Self::exposure_row(view, row_x, y, label_w, show_detail);
    }

    fn row_label(
        view: &mut View<'_>,
        x: f32,
        y: f32,
        label_w: f32,
        show_detail: bool,
        title: &str,
        detail: &str,
    ) {
        let title_w = label_w.clamp(60.0, 150.0);
        view.text(
            RectF::new(x, y + 7.0, title_w, 20.0),
            &abbreviate(title, 30),
            TextStyle::new(12.5, 650),
            view.pal.text,
            TextAlign::Left,
        );
        if show_detail {
            view.text(
                RectF::new(x, y + 47.0, label_w, 16.0),
                &abbreviate(detail, 96),
                TextStyle::new(9.5, 450),
                view.pal.muted,
                TextAlign::Left,
            );
        }
    }

    fn field_title(field: Option<&FieldView>, path: &str) -> String {
        field
            .map(|field| field.label.clone())
            .unwrap_or_else(|| format!("{path} unavailable"))
    }

    fn field_detail(view: &View<'_>, path: &str, field: Option<&FieldView>) -> String {
        let mut parts = Vec::new();
        if let Some(field) = field {
            parts.push(format!("{} {}", field.label, field.value_text()));
            let detail = field.field_detail();
            if !detail.is_empty() {
                parts.push(detail);
            }
        }
        if let Some(reason) = view
            .hit_disabled_reason(Hit::Refresh)
            .and_then(|_| view.state.field_disable_reason(path))
        {
            parts.push(reason);
        } else if let Some(reason) = view.state.field_disable_reason(path) {
            parts.push(reason);
        }
        if parts.is_empty() {
            path.to_string()
        } else {
            parts.join(" · ")
        }
    }

    fn brightness_row(view: &mut View<'_>, x: f32, y: f32, label_w: f32, show_detail: bool) {
        let field = view.state.field("image.brightness").cloned();
        let title = Self::field_title(field.as_ref(), "image.brightness");
        let detail = Self::field_detail(view, "image.brightness", field.as_ref());
        Self::row_label(view, x, y, label_w, show_detail, &title, &detail);
        let min = field.as_ref().and_then(|f| f.min).unwrap_or(0.0);
        let max = field.as_ref().and_then(|f| f.max).unwrap_or(100.0);
        let value = view.state.brightness_value().unwrap_or(min);
        let fraction = if max > min {
            ((value - min) / (max - min)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let track = RectF::new(x + 160.0, y + 18.0, 130.0, 18.0);
        let ty = track.y + 7.0;
        view.fill_round(
            RectF::new(track.x, ty, 130.0, 4.0),
            RADIUS_CONTROL,
            view.pal.border,
        );
        view.fill_round(
            RectF::new(track.x, ty, 130.0 * fraction, 4.0),
            RADIUS_CONTROL,
            view.pal.accent,
        );
        let marker_x = track.x + 130.0 * fraction;
        view.circle((marker_x, ty + 2.0), 7.0, view.pal.accent);
        view.circle((marker_x, ty + 2.0), 3.0, view.pal.white);
        let value_rect = RectF::new(x + 306.0, y + 13.0, 58.0, 24.0);
        view.fill_round(
            RectF::new(value_rect.x, value_rect.y, value_rect.w, value_rect.h),
            RADIUS_CONTROL,
            view.pal.subtle,
        );
        view.stroke_round(
            RectF::new(value_rect.x, value_rect.y, value_rect.w, value_rect.h),
            RADIUS_CONTROL,
            view.pal.border,
            1.0,
        );
        let value_text = match &field {
            Some(field) => field.value_with_number(value),
            None => "—".into(),
        };
        view.text(
            RectF::new(value_rect.x, value_rect.y + 4.0, value_rect.w, 18.0),
            &abbreviate(&value_text, 12),
            TextStyle::new(11.0, 600),
            view.pal.text,
            TextAlign::Center,
        );
        let apply = RectF::new(x + 374.0, y + 13.0, 70.0, 24.0);
        let pending = field.as_ref().and_then(|f| f.pending.as_ref()).is_some();
        let dirty = view.state.brightness_dirty();
        let label = if pending && !dirty {
            "Pending"
        } else {
            "Apply"
        };
        view.button(Hit::ApplyBrightness, apply, label, dirty);
        let slider_rect = RectF::new(track.x - 8.0, y + 8.0, 146.0, 40.0);
        view.state.brightness_slider = slider_rect;
        let slider_disabled = view.hit_disabled_reason(Hit::BrightnessSlider).is_some();
        view.a11y_hit(Hit::BrightnessSlider, slider_rect, slider_disabled);
        view.focus_ring(Hit::BrightnessSlider, track, RADIUS_CONTROL);
    }

    fn frame_rate_row(view: &mut View<'_>, x: f32, y: f32, label_w: f32, show_detail: bool) {
        let field = view.state.field("image.frame_rate").cloned();
        let title = Self::field_title(field.as_ref(), "image.frame_rate");
        let detail = Self::field_detail(view, "image.frame_rate", field.as_ref());
        Self::row_label(view, x, y, label_w, show_detail, &title, &detail);
        let current = field.as_ref().and_then(FieldView::number);
        let options = view.state.frame_rate_options();
        let mut fx = x + 160.0;
        for fps in options {
            Self::fps_segment(view, fx, y, fps, current);
            fx += 86.0;
        }
    }

    fn fps_segment(view: &mut View<'_>, x: f32, y: f32, fps: u32, current: Option<f64>) {
        let rect = RectF::new(x, y + 13.0, 78.0, 28.0);
        let hit = Hit::FrameRate(fps);
        let selected = current.is_some_and(|value| (value - f64::from(fps)).abs() < 1e-9);
        let disabled = view.hit_disabled_reason(hit).is_some();
        let hovered = view.is_hover(hit);
        let (bg, border, text) = if disabled {
            (view.pal.subtle, view.pal.border, view.pal.muted)
        } else if selected {
            (view.pal.accent_soft, view.pal.accent, view.pal.accent)
        } else if hovered {
            (view.pal.hover, view.pal.border, view.pal.text)
        } else {
            (view.pal.subtle, view.pal.border, view.pal.muted)
        };
        view.fill_round(
            RectF::new(rect.x, rect.y, rect.w, rect.h),
            RADIUS_CONTROL,
            bg,
        );
        view.stroke_round(
            RectF::new(rect.x, rect.y, rect.w, rect.h),
            RADIUS_CONTROL,
            border,
            if selected { 1.5 } else { 1.0 },
        );
        let unit = view
            .state
            .field("image.frame_rate")
            .and_then(|field| field.unit.clone())
            .unwrap_or_default();
        let label = if unit.is_empty() {
            format!("{fps}")
        } else {
            format!("{fps} {unit}")
        };
        view.text(
            RectF::new(rect.x, rect.y + 5.0, rect.w, 18.0),
            &label,
            TextStyle::new(11.0, 600),
            text,
            TextAlign::Center,
        );
        view.register_hit(hit, rect);
    }

    fn auto_zoom_row(view: &mut View<'_>, x: f32, y: f32, label_w: f32, show_detail: bool) {
        let field = view.state.field("framing.auto_zoom").cloned();
        let title = Self::field_title(field.as_ref(), "framing.auto_zoom");
        let detail = Self::field_detail(view, "framing.auto_zoom", field.as_ref());
        Self::row_label(view, x, y, label_w, show_detail, &title, &detail);
        let toggle = RectF::new(x + 160.0, y + 15.0, 46.0, 24.0);
        let on = field.as_ref().and_then(FieldView::boolean).unwrap_or(false);
        let disabled = view.hit_disabled_reason(Hit::AutoZoom).is_some();
        let bg = if disabled {
            view.pal.border
        } else if on {
            view.pal.accent
        } else {
            view.pal.border
        };
        view.fill_round(
            RectF::new(toggle.x, toggle.y, toggle.w, toggle.h),
            TOGGLE_RADIUS,
            bg,
        );
        let knob_x = toggle.x + if on { 34.0 } else { 12.0 };
        view.circle((knob_x, toggle.y + 12.0), 8.0, view.pal.white);
        let state_text = match field.as_ref() {
            Some(field) => format!(
                "{} · {}",
                field.value_text(),
                field
                    .pending_text()
                    .unwrap_or_else(|| field.constraints_text())
            ),
            None => "—".into(),
        };
        view.text(
            RectF::new(toggle.x + 56.0, y + 18.0, 280.0, 18.0),
            &abbreviate(&state_text, 40),
            TextStyle::new(10.5, 500),
            view.pal.muted,
            TextAlign::Left,
        );
        view.register_hit(
            Hit::AutoZoom,
            RectF::new(toggle.x - 6.0, y + 5.0, 250.0, 44.0),
        );
    }

    fn exposure_row(view: &mut View<'_>, x: f32, y: f32, label_w: f32, show_detail: bool) {
        let field = view.state.field("exposure.time").cloned();
        let title = Self::field_title(field.as_ref(), "exposure.time");
        let detail = Self::field_detail(view, "exposure.time", field.as_ref());
        Self::row_label(view, x, y, label_w, show_detail, &title, &detail);
        view.button(
            Hit::ExposureMinus,
            RectF::new(x + 160.0, y + 13.0, 28.0, 28.0),
            "−",
            false,
        );
        let field_rect = RectF::new(x + 196.0, y + 13.0, 110.0, 28.0);
        view.fill_round(
            RectF::new(field_rect.x, field_rect.y, field_rect.w, field_rect.h),
            RADIUS_CONTROL,
            view.pal.subtle,
        );
        view.stroke_round(
            RectF::new(field_rect.x, field_rect.y, field_rect.w, field_rect.h),
            RADIUS_CONTROL,
            view.pal.border,
            1.0,
        );
        let value_text = match (field.as_ref(), view.state.exposure_value()) {
            (Some(field), Some(value)) => field.value_with_number(value),
            (Some(field), None) => field.value_text(),
            _ => "—".into(),
        };
        view.text(
            RectF::new(
                field_rect.x + 10.0,
                field_rect.y + 5.0,
                field_rect.w - 20.0,
                18.0,
            ),
            &abbreviate(&value_text, 14),
            TextStyle::new(11.0, 600),
            view.pal.text,
            TextAlign::Left,
        );
        view.button(
            Hit::ExposurePlus,
            RectF::new(x + 314.0, y + 13.0, 28.0, 28.0),
            "+",
            false,
        );
        let apply = RectF::new(x + 352.0, y + 13.0, 70.0, 24.0);
        let pending = field.as_ref().and_then(|f| f.pending.as_ref()).is_some();
        let dirty = view.state.exposure_dirty();
        let label = if pending && !dirty {
            "Pending"
        } else {
            "Apply"
        };
        view.button(Hit::ApplyExposure, apply, label, dirty);
        let actual = view.state.exposure_actual();
        let draft = view.state.exposure_value();
        let note = match (actual, draft) {
            (Some(actual), Some(draft)) if (actual - draft).abs() >= 1e-9 => {
                format!(
                    "reads {} → draft {}",
                    field
                        .as_ref()
                        .map(|f| f.value_with_number(actual))
                        .unwrap_or_else(|| actual.to_string()),
                    field
                        .as_ref()
                        .map(|f| f.value_with_number(draft))
                        .unwrap_or_else(|| draft.to_string())
                )
            }
            (Some(actual), _) => format!(
                "reads {}",
                field
                    .as_ref()
                    .map(|f| f.value_with_number(actual))
                    .unwrap_or_else(|| actual.to_string())
            ),
            _ => "no readback yet".into(),
        };
        view.text(
            RectF::new(x + 428.0, y + 18.0, 100.0, 16.0),
            &abbreviate(&note, 40),
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }
}
