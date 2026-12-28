use crate::binding::format_json_value;
use crate::layout::Layout;
use crate::model::{ConnectionState, Hit, RectF, State, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::preview::PreviewState;
use crate::theme::{CONTENT_X, Color};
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
        let reset = RectF::new(x + content_w - 216.0, 14.0, 104.0, 28.0);
        view.button(Hit::OverviewReset, reset, "Factory reset", false);
        let check = RectF::new(x + content_w - 356.0, 14.0, 130.0, 28.0);
        view.button(Hit::DiagnosticsRunCheck, check, "Run camera check", false);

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
        let conn = view.state.connection_label().to_string();
        let (conn_color, conn_dot) = match &view.state.connection {
            ConnectionState::Disconnected(_) => (view.pal.red, Some(view.pal.red)),
            ConnectionState::Connecting => (view.pal.amber, Some(view.pal.amber)),
            ConnectionState::Connected if view.state.error.is_some() => {
                (view.pal.red, Some(view.pal.red))
            }
            ConnectionState::Connected if !view.state.available => {
                (view.pal.amber, Some(view.pal.amber))
            }
            ConnectionState::Connected => (view.pal.green, Some(view.pal.green)),
        };
        cursor = Self::pill(view, cursor, strip, &conn, conn_color, conn_dot);
        if view.state.is_connected() && view.state.device_id.is_some() {
            if view.state.asleep {
                cursor = Self::pill(view, cursor, strip, "Asleep", view.pal.amber, None);
            } else {
                cursor = Self::pill(view, cursor, strip, "Awake", view.pal.text, None);
            }
            let air = abbreviate(&view.state.on_air_text(), 24);
            cursor = Self::pill(view, cursor, strip, &air, view.pal.muted, None);
            let rev = view
                .state
                .rev
                .map(|rev| format!("rev {rev}"))
                .unwrap_or_else(|| "rev —".into());
            cursor = Self::pill(view, cursor, strip, &rev, view.pal.muted, None);
            if !view.state.pending.is_empty() {
                let pending = format!("pending {}", view.state.pending.len());
                cursor = Self::pill(view, cursor, strip, &pending, view.pal.amber, None);
                let _ = cursor;
            }
        }
        let live = match view.state.preview.state {
            PreviewState::Running => "preview live",
            PreviewState::Starting => "preview starting",
            PreviewState::Stopping => "preview stopping",
            PreviewState::Asleep => "preview asleep",
            PreviewState::Conflict => "preview blocked",
            PreviewState::Unavailable | PreviewState::Error => "preview error",
            PreviewState::Idle => "preview idle",
        };
        let event = format!("Last event {}", abbreviate(&view.state.last_event, 38));
        let right = format!("{live} · {event}");
        let (measured, _) = view.measure_text(&right, TextStyle::new(10.0, 500));
        let rw = measured.max(140.0).min(strip.w * 0.38);
        view.text(
            RectF::new(strip.x + strip.w - rw - 14.0, strip.y + 11.0, rw, 20.0),
            &right,
            TextStyle::new(10.0, 500),
            view.pal.muted,
            TextAlign::Right,
        );
    }

    fn pill(
        view: &mut View<'_>,
        cursor: f32,
        strip: RectF,
        text: &str,
        color: Color,
        dot: Option<Color>,
    ) -> f32 {
        let (measured, _) = view.measure_text(text, TextStyle::new(11.0, 600));
        let width = (measured + if dot.is_some() { 32.0 } else { 22.0 }).clamp(48.0, 170.0);
        view.pill(
            RectF::new(cursor, strip.y + 9.0, width, 24.0),
            text,
            color,
            dot,
        );
        cursor + width + 8.0
    }

    fn health(view: &mut View<'_>, rect: RectF) {
        view.card(rect, "Camera health", None);
        let rows = Self::health_rows(view.state);
        let mut y = rect.y + 44.0;
        for (title, detail, dot) in rows {
            view.circle((rect.x + 21.0, y + 7.0), 3.5, dot);
            view.text(
                RectF::new(rect.x + 32.0, y - 3.0, rect.w - 48.0, 20.0),
                &title,
                TextStyle::new(12.5, 650),
                view.pal.text,
                TextAlign::Left,
            );
            view.text(
                RectF::new(rect.x + 32.0, y + 15.0, rect.w - 48.0, 20.0),
                &detail,
                TextStyle::new(10.5, 450),
                view.pal.muted,
                TextAlign::Left,
            );
            y += 36.0;
        }
    }

    fn health_rows(state: &State) -> Vec<(String, String, Color)> {
        let pal = crate::theme::Palette::for_state(state.dark, state.high_contrast);
        let first = match &state.connection {
            ConnectionState::Connecting => (
                "Connecting to daemon".to_string(),
                "Waiting for the daemon hello".to_string(),
                pal.amber,
            ),
            ConnectionState::Disconnected(message) => (
                "Daemon disconnected".to_string(),
                abbreviate(message, 96),
                pal.red,
            ),
            ConnectionState::Connected if state.device_id.is_none() => (
                "No camera selected".to_string(),
                "The daemon reports no supported device".to_string(),
                pal.muted,
            ),
            ConnectionState::Connected if !state.available => (
                "Camera unavailable".to_string(),
                abbreviate(
                    state
                        .error
                        .as_deref()
                        .unwrap_or("The camera is not available"),
                    96,
                ),
                pal.amber,
            ),
            ConnectionState::Connected if state.error.is_some() => (
                "Command error".to_string(),
                abbreviate(state.error.as_deref().unwrap_or(""), 96),
                pal.red,
            ),
            ConnectionState::Connected if state.asleep => (
                "Camera asleep".to_string(),
                "Wake it before changing settings; some writes are ignored while asleep."
                    .to_string(),
                pal.amber,
            ),
            ConnectionState::Connected if state.on_air => (
                "Camera on air".to_string(),
                if state.preview.is_active() {
                    "Streaming this camera from the preview.".to_string()
                } else if state.on_air_apps.is_empty() {
                    "Another application is streaming the camera.".to_string()
                } else {
                    format!("Another app is streaming: {}", state.on_air_apps.join(", "))
                },
                pal.accent,
            ),
            ConnectionState::Connected => (
                "Camera ready".to_string(),
                "Awake, not streaming and no pending writes.".to_string(),
                pal.green,
            ),
        };
        let firmware = state.firmware().unwrap_or("—");
        let name = state.device_name().unwrap_or("No device");
        let usb = state.usb_id().unwrap_or_else(|| "—".into());
        let second = (
            format!("Firmware {firmware}"),
            format!("{name} · USB {usb}"),
            pal.accent,
        );
        let third = if !state.pending.is_empty() {
            (
                "Pending readback".to_string(),
                abbreviate(&state.pending_text(), 96),
                pal.amber,
            )
        } else if !state.unread.is_empty() {
            (
                "Unread leaves".to_string(),
                abbreviate(&state.unread_text(), 96),
                pal.amber,
            )
        } else if state.on_air && !state.preview.is_active() {
            (
                if state.on_air_apps.is_empty() {
                    "Camera on air".to_string()
                } else {
                    state.on_air_text()
                },
                "Camera held by another application".to_string(),
                pal.accent,
            )
        } else {
            let rev = state
                .rev
                .map(|rev| format!("rev {rev}"))
                .unwrap_or_else(|| "rev —".into());
            (
                "Settings settled".to_string(),
                format!("{rev} · no pending writes"),
                pal.green,
            )
        };
        vec![first, second, third]
    }

    fn quick(view: &mut View<'_>, rect: RectF) {
        view.card(rect, "Quick controls", None);
        let mut x = rect.x + 16.0;
        let y = rect.y + 44.0;
        let asleep = view.state.asleep;
        let sleep_label = if asleep {
            "Wake camera"
        } else {
            "Sleep camera"
        };
        view.button(
            Hit::Sleep,
            RectF::new(x, y, if asleep { 112.0 } else { 110.0 }, 30.0),
            sleep_label,
            asleep,
        );
        x += 118.0;
        let stop_label = if view.state.tracking.as_deref() == Some("static") {
            "Tracking off"
        } else {
            "Stop tracking"
        };
        view.button(
            Hit::StopTracking,
            RectF::new(x, y, 110.0, 30.0),
            stop_label,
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
            RectF::new(rect.x + 16.0, cy + 5.0, 92.0, 18.0),
            "Tracking mode",
            TextStyle::new(10.5, 650),
            view.pal.text,
            TextAlign::Left,
        );
        if view.state.tracking_modes.is_empty() {
            view.text(
                RectF::new(rect.x + 112.0, cy + 5.0, rect.w - 128.0, 18.0),
                "No tracking mode values",
                TextStyle::new(10.5, 450),
                view.pal.muted,
                TextAlign::Left,
            );
        } else {
            let modes = view.state.tracking_modes.clone();
            let current = view.state.tracking.clone();
            let mut cursor = rect.x + 112.0;
            let mut row_y = cy;
            let max_x = rect.x + rect.w - 16.0;
            for (index, mode) in modes.iter().enumerate() {
                let label = crate::views::label_for_mode(mode);
                let (measured, _) = view.measure_text(&label, TextStyle::new(10.5, 600));
                let width = measured + 22.0;
                if cursor + width > max_x {
                    cursor = rect.x + 16.0;
                    row_y += 28.0;
                }
                let active = current.as_deref() == Some(mode.as_str());
                let reason = view.hit_disabled_reason(Hit::TrackingMode(index));
                let (bg, border, text_color) = if active {
                    (view.pal.accent_soft, view.pal.accent, view.pal.accent)
                } else if reason.is_some() {
                    (view.pal.subtle, view.pal.border, view.pal.muted)
                } else if view.is_hover(Hit::TrackingMode(index)) {
                    (view.pal.hover, view.pal.border, view.pal.text)
                } else {
                    (view.pal.subtle, view.pal.border, view.pal.text)
                };
                let chip = RectF::new(cursor, row_y, width, 23.0);
                view.fill_round(chip, 7.0, bg);
                view.stroke_round(chip, 7.0, border, if active { 1.5 } else { 1.0 });
                view.text(
                    RectF::new(chip.x, chip.y + 3.0, chip.w, 18.0),
                    &label,
                    TextStyle::new(10.5, 600),
                    text_color,
                    TextAlign::Center,
                );
                view.register_hit(Hit::TrackingMode(index), chip);
                cursor += width + 6.0;
            }
        }
        let detail_y = rect.y + rect.h - 22.0;
        let detail = if let Some(reason) = view.state.field_disable_reason("tracking.mode") {
            format!("Tracking mode: {reason}")
        } else if let Some(field) = view.state.field("tracking.mode") {
            format!(
                "{} · {} · readback {}",
                field.label,
                field.constraints_text(),
                field
                    .pending_text()
                    .unwrap_or_else(|| current_or_unread(view.state))
            )
        } else {
            "Tracking mode readback unavailable".into()
        };
        view.text(
            RectF::new(rect.x + 16.0, detail_y, rect.w - 32.0, 16.0),
            &abbreviate(&detail, 100),
            TextStyle::new(9.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }
}

fn current_or_unread(state: &State) -> String {
    match state.field("tracking.mode") {
        Some(field) => {
            if field.unread {
                "unread".to_string()
            } else if let Some(pending) = &field.pending {
                format!("pending {}", format_json_value(pending))
            } else {
                field.value_text()
            }
        }
        None => "unavailable".into(),
    }
}
