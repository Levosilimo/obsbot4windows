use crate::binding::format_json_value;
use crate::layout::Layout;
use crate::model::{ConnectionState, Hit, RectF, State, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::preview::PreviewState;
use crate::status::StatusSeverity;
use crate::theme::{CONTENT_X, Color, RADIUS_CARD, RADIUS_CONTROL};
use crate::view::View;

pub struct Overview;

impl Overview {
    pub fn draw_header(view: &mut View<'_>, layout: &Layout) {
        let x = CONTENT_X;
        let [support, check, reset, refresh] = layout.header_actions;
        view.text(
            RectF::new(x, 12.0, 400.0, 30.0),
            "Overview",
            TextStyle::new(21.0, 700),
            view.pal.text,
            TextAlign::Left,
        );
        view.button(Hit::Refresh, refresh, "Refresh state", false);
        view.button(Hit::OverviewReset, reset, "Factory reset", false);
        view.button(Hit::DiagnosticsRunCheck, check, "Run camera check", false);
        view.button(Hit::ExportSupportBundle, support, "Support bundle", false);

        let strip = layout.strip;
        view.fill_round(
            RectF::new(strip.x, strip.y, strip.w, strip.h),
            RADIUS_CARD,
            view.pal.card,
        );
        view.stroke_round(
            RectF::new(strip.x, strip.y, strip.w, strip.h),
            RADIUS_CARD,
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
        let right_x = strip.x + strip.w - rw - 14.0;
        if cursor + 12.0 <= right_x {
            view.text(
                RectF::new(right_x, strip.y + 11.0, rw, 20.0),
                &right,
                TextStyle::new(10.0, 500),
                view.pal.muted,
                TextAlign::Right,
            );
        }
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

    pub fn draw_cards(view: &mut View<'_>, layout: &Layout) {
        Self::health(view, layout.health);
        Self::quick(view, layout.quick);
    }

    fn health(view: &mut View<'_>, rect: RectF) {
        let items = crate::status::status_items(view.state);
        let badge = if items
            .iter()
            .any(|item| item.severity == StatusSeverity::Error)
        {
            Some("action needed")
        } else if items
            .iter()
            .any(|item| item.severity == StatusSeverity::Warning)
        {
            Some("check")
        } else {
            Some("healthy")
        };
        view.card(rect, "Camera status", badge);
        if let Some(primary) = items.first() {
            let dot = match primary.severity {
                StatusSeverity::Error => view.pal.red,
                StatusSeverity::Warning => view.pal.amber,
                StatusSeverity::Info => view.pal.accent,
                StatusSeverity::Ok => view.pal.green,
            };
            let action = match primary.severity {
                StatusSeverity::Info => primary
                    .action
                    .clone()
                    .filter(|action| action.hit == Hit::OpenPreview),
                StatusSeverity::Ok => Some(crate::status::StatusAction {
                    label: "Open preview".into(),
                    hit: Hit::OpenPreview,
                }),
                _ => primary.action.clone(),
            };
            let row_y = rect.y + 46.0;
            let action_w = action.as_ref().map_or(0.0, |_| 124.0);
            let text_w = (rect.w - 48.0 - action_w).max(80.0);
            view.circle((rect.x + 21.0, row_y + 8.0), 4.0, dot);
            view.text(
                RectF::new(rect.x + 32.0, row_y, text_w, 20.0),
                &abbreviate(&primary.title, 60),
                TextStyle::new(13.5, 700),
                view.pal.text,
                TextAlign::Left,
            );
            view.text(
                RectF::new(rect.x + 32.0, row_y + 19.0, text_w, 18.0),
                &abbreviate(&primary.detail, 110),
                TextStyle::new(10.5, 450),
                view.pal.muted,
                TextAlign::Left,
            );
            if let Some(action) = &action {
                let button = RectF::new(rect.x + rect.w - 16.0 - 116.0, row_y + 2.0, 116.0, 28.0);
                let primary_action = matches!(
                    primary.severity,
                    StatusSeverity::Error | StatusSeverity::Warning
                );
                view.button(
                    action.hit,
                    button,
                    &abbreviate(&action.label, 20),
                    primary_action,
                );
            }
            let mut extra_y = row_y + 42.0;
            for item in items.iter().skip(1).take(2) {
                let dot = match item.severity {
                    StatusSeverity::Error => view.pal.red,
                    StatusSeverity::Warning => view.pal.amber,
                    StatusSeverity::Info => view.pal.accent,
                    StatusSeverity::Ok => view.pal.green,
                };
                view.circle((rect.x + 21.0, extra_y + 5.0), 3.0, dot);
                view.text(
                    RectF::new(rect.x + 32.0, extra_y, rect.w - 48.0, 18.0),
                    &abbreviate(&item.title, 60),
                    TextStyle::new(11.5, 650),
                    view.pal.text,
                    TextAlign::Left,
                );
                view.text(
                    RectF::new(rect.x + 32.0, extra_y + 14.0, rect.w - 48.0, 16.0),
                    &abbreviate(&item.detail, 110),
                    TextStyle::new(9.8, 450),
                    view.pal.muted,
                    TextAlign::Left,
                );
                extra_y += 29.0;
            }
        }
        let events_y = rect.y + rect.h - 64.0;
        view.line(
            (rect.x, events_y),
            (rect.x + rect.w, events_y),
            view.pal.border,
            1.0,
        );
        view.text(
            RectF::new(rect.x + 16.0, events_y + 7.0, rect.w - 32.0, 18.0),
            "Recent activity",
            TextStyle::new(11.0, 650),
            view.pal.text,
            TextAlign::Left,
        );
        let events = view
            .state
            .events
            .iter()
            .rev()
            .take(2)
            .map(|event| {
                format!(
                    "+{:.0}s {} · {}",
                    event.timestamp_ms as f64 / 1000.0,
                    event.kind,
                    abbreviate(&event.message, 82)
                )
            })
            .collect::<Vec<_>>();
        if events.is_empty() {
            view.text(
                RectF::new(rect.x + 16.0, events_y + 27.0, rect.w - 32.0, 18.0),
                "No events yet",
                TextStyle::new(9.8, 450),
                view.pal.muted,
                TextAlign::Left,
            );
        } else {
            for (index, line) in events.iter().enumerate() {
                view.text(
                    RectF::new(
                        rect.x + 16.0,
                        events_y + 27.0 + index as f32 * 18.0,
                        rect.w - 32.0,
                        18.0,
                    ),
                    line,
                    TextStyle::new(9.8, 450),
                    view.pal.muted,
                    TextAlign::Left,
                );
            }
        }
    }

    fn quick(view: &mut View<'_>, rect: RectF) {
        view.card(rect, "Quick actions", None);
        let compact = rect.w < 560.0;
        let gap = 8.0;
        let button_w = if compact {
            ((rect.w - 32.0 - gap) * 0.5).max(80.0)
        } else {
            ((rect.w - 32.0 - gap * 3.0) * 0.25).max(100.0)
        };
        let asleep = view.state.asleep;
        let sleep_label = if asleep {
            "Wake camera"
        } else {
            "Sleep camera"
        };
        let stop_label = if view.state.tracking.as_deref() == Some("static") {
            "Tracking off"
        } else {
            "Stop tracking"
        };
        let actions = [
            (Hit::Sleep, sleep_label, asleep),
            (Hit::StopTracking, stop_label, false),
            (Hit::OpenPreview, "Open preview", false),
            (Hit::OpenGimbal, "Open gimbal pad", false),
        ];
        for (index, (hit, label, primary)) in actions.into_iter().enumerate() {
            let column = if compact { index % 2 } else { index };
            let row = if compact { index / 2 } else { 0 };
            let x = rect.x + 16.0 + column as f32 * (button_w + gap);
            let y = rect.y + 44.0 + row as f32 * 34.0;
            view.button(hit, RectF::new(x, y, button_w, 30.0), label, primary);
        }

        let cy = rect.y + 88.0 + if compact { 34.0 } else { 0.0 };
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
            let mut chip_bottom = 0.0_f32;
            for (index, mode) in modes.iter().enumerate() {
                let label = crate::views::label_for_mode(mode);
                let (measured, _) = view.measure_text(&label, TextStyle::new(10.0, 600));
                let width = measured + 10.0;
                if cursor > rect.x + 112.0 && cursor + width > max_x {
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
                chip_bottom = chip_bottom.max(chip.y + chip.h);
                view.fill_round(chip, RADIUS_CONTROL, bg);
                view.stroke_round(chip, RADIUS_CONTROL, border, if active { 1.5 } else { 1.0 });
                view.text(
                    RectF::new(chip.x, chip.y + 4.0, chip.w, 18.0),
                    &label,
                    TextStyle::new(10.0, 600),
                    text_color,
                    TextAlign::Center,
                );
                view.register_hit(Hit::TrackingMode(index), chip);
                cursor += width + 4.0;
            }
            if chip_bottom + 4.0 > rect.y + rect.h - 22.0 {
                return;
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
