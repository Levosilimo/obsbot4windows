use crate::model::{Hit, RectF, abbreviate};
use crate::painter::{TextAlign, TextStyle};
use crate::preview::{PreviewData, PreviewState};
use crate::view::View;

pub struct PreviewCard;

impl PreviewCard {
    pub fn draw(view: &mut View<'_>, rect: RectF) {
        let state = view.state.preview.state;
        view.card(rect, "Camera preview", Some(state.label()));
        let actions = RectF::new(rect.x + 16.0, rect.y + 40.0, rect.w - 32.0, 26.0);
        let button_w = (actions.w - 16.0) / 3.0;
        let start_label = match state {
            PreviewState::Conflict => "Start anyway",
            PreviewState::Error | PreviewState::Unavailable => "Retry",
            _ => "Start",
        };
        let stop_label = match state {
            PreviewState::Conflict
            | PreviewState::Asleep
            | PreviewState::Unavailable
            | PreviewState::Error => "Cancel",
            _ => "Stop",
        };
        view.button(
            Hit::PreviewStart,
            RectF::new(actions.x, actions.y, button_w, actions.h),
            start_label,
            true,
        );
        view.button(
            Hit::PreviewStop,
            RectF::new(actions.x + button_w + 8.0, actions.y, button_w, actions.h),
            stop_label,
            false,
        );
        view.button(
            Hit::PreviewSnapshot,
            RectF::new(
                actions.x + (button_w + 8.0) * 2.0,
                actions.y,
                button_w,
                actions.h,
            ),
            "Snapshot",
            false,
        );

        let frame = RectF::new(rect.x + 16.0, rect.y + 72.0, rect.w - 32.0, 150.0);
        view.fill_round(frame, 9.0, view.pal.pad);
        let preview = view.state.preview.clone();
        Self::frame(view, frame, &preview, state);
        Self::status(view, rect, &preview);
        Self::stats(view, rect, &preview);
        Self::snapshot(view, rect, &preview);
    }

    fn frame(view: &mut View<'_>, frame: RectF, preview: &PreviewData, state: PreviewState) {
        if preview.has_frame() && state == PreviewState::Running {
            view.preview_frame(&preview.pixels, preview.size, preview.seq, frame);
            Self::live_badge(view, frame, preview.stalled);
            Self::format_badge(view, frame, &preview.format_line());
            return;
        }
        let (title, detail, color) = match state {
            PreviewState::Error => (
                "Preview error".to_string(),
                preview.message.clone().unwrap_or_default(),
                view.pal.red,
            ),
            PreviewState::Unavailable => (
                "Preview unavailable".to_string(),
                preview.message.clone().unwrap_or_default(),
                view.pal.red,
            ),
            PreviewState::Conflict => {
                let apps = if preview.conflict_apps.is_empty() {
                    preview.message.clone().unwrap_or_default()
                } else {
                    preview.conflict_apps.join(", ")
                };
                ("Camera in use".to_string(), apps, view.pal.amber)
            }
            PreviewState::Asleep => (
                "Camera asleep".to_string(),
                preview
                    .message
                    .clone()
                    .unwrap_or_else(|| "Wake the camera before starting the preview.".into()),
                view.pal.amber,
            ),
            PreviewState::Starting => (
                "Opening Media Foundation preview…".to_string(),
                preview.message.clone().unwrap_or_default(),
                view.pal.muted,
            ),
            PreviewState::Stopping => (
                "Stopping preview…".to_string(),
                String::new(),
                view.pal.muted,
            ),
            PreviewState::Idle => ("Preview stopped".to_string(), String::new(), view.pal.muted),
            PreviewState::Running => (
                "Waiting for the first frame…".to_string(),
                preview.message.clone().unwrap_or_default(),
                view.pal.muted,
            ),
        };
        let y = frame.y + 56.0;
        view.text(
            RectF::new(frame.x + 10.0, y, frame.w - 20.0, 22.0),
            &title,
            TextStyle::new(11.5, 600),
            color,
            TextAlign::Center,
        );
        if !detail.is_empty() {
            let detail = abbreviate(&detail, 44);
            view.text(
                RectF::new(frame.x + 12.0, y + 22.0, frame.w - 24.0, 38.0),
                &detail,
                TextStyle::new(10.0, 450),
                view.pal.muted,
                TextAlign::Center,
            );
        }
    }

    fn live_badge(view: &mut View<'_>, frame: RectF, stalled: bool) {
        let live = RectF::new(frame.x + 10.0, frame.y + 10.0, 68.0, 22.0);
        let (bg, color, label) = if stalled {
            (view.pal.red_soft, view.pal.red, "STALLED")
        } else {
            (view.pal.green_soft, view.pal.green, "LIVE")
        };
        view.fill_round(live, 11.0, bg);
        view.circle((live.x + 12.0, live.y + 11.0), 3.0, color);
        view.text(
            RectF::new(live.x + 20.0, live.y + 4.0, live.w - 24.0, 16.0),
            label,
            TextStyle::new(9.5, 700),
            color,
            TextAlign::Left,
        );
    }

    fn format_badge(view: &mut View<'_>, frame: RectF, format: &str) {
        let info = RectF::new(frame.x + 10.0, frame.y + frame.h - 32.0, 196.0, 22.0);
        view.fill_round(info, 6.0, view.pal.sidebar);
        view.text(
            RectF::new(info.x + 8.0, info.y + 4.0, info.w - 16.0, 16.0),
            &abbreviate(format, 34),
            TextStyle::new(9.5, 550),
            view.pal.text,
            TextAlign::Left,
        );
    }

    fn status(view: &mut View<'_>, rect: RectF, preview: &PreviewData) {
        let red = view.pal.red;
        let amber = view.pal.amber;
        let green = view.pal.green;
        let muted = view.pal.muted;
        let (text, color) = if preview.stalled {
            (
                format!(
                    "Stalled · last frame {} ms ago",
                    preview.last_frame_age_ms.unwrap_or_default()
                ),
                red,
            )
        } else if let Some(message) = &preview.message {
            (
                abbreviate(message, 58),
                if preview.state == PreviewState::Error
                    || preview.state == PreviewState::Unavailable
                {
                    red
                } else if preview.state == PreviewState::Conflict
                    || preview.state == PreviewState::Asleep
                {
                    amber
                } else {
                    muted
                },
            )
        } else if preview.state == PreviewState::Running {
            ("Streaming".into(), green)
        } else {
            (preview.state.label().into(), muted)
        };
        view.text(
            RectF::new(rect.x + 16.0, rect.y + 228.0, rect.w - 32.0, 16.0),
            &text,
            TextStyle::new(9.5, 550),
            color,
            TextAlign::Left,
        );
    }

    fn stats(view: &mut View<'_>, rect: RectF, preview: &PreviewData) {
        let age = preview
            .last_frame_age_ms
            .map(|value| format!("{value} ms"))
            .unwrap_or_else(|| "—".into());
        let first = preview
            .first_frame_ms
            .map(|value| format!("{value} ms"))
            .unwrap_or_else(|| "—".into());
        let stats = if preview.state == PreviewState::Running {
            format!(
                "Frames {} · {:.1} fps · age {} · drop {} · first {}",
                preview.frames, preview.measured_fps, age, preview.dropped_frames, first
            )
        } else {
            format!(
                "Frames {} · timeout {} ms · first {}",
                preview.frames, preview.first_frame_timeout_ms, first
            )
        };
        view.text(
            RectF::new(rect.x + 16.0, rect.y + 246.0, rect.w - 32.0, 16.0),
            &stats,
            TextStyle::new(9.0, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn snapshot(view: &mut View<'_>, rect: RectF, preview: &PreviewData) {
        let (text, color) = if let Some(error) = &preview.snapshot_error {
            (format!("Snapshot failed: {error}"), view.pal.red)
        } else if let Some(snapshot) = &preview.snapshot {
            (
                format!(
                    "Snapshot {}×{} · {}",
                    snapshot.width,
                    snapshot.height,
                    path_tail(&snapshot.path)
                ),
                view.pal.muted,
            )
        } else {
            return;
        };
        view.text(
            RectF::new(rect.x + 16.0, rect.y + 264.0, rect.w - 32.0, 16.0),
            &text,
            TextStyle::new(9.0, 450),
            color,
            TextAlign::Left,
        );
    }
}

fn path_tail(path: &str) -> String {
    if path.chars().count() <= 44 {
        return path.to_string();
    }
    let tail: String = path
        .chars()
        .rev()
        .take(40)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}
