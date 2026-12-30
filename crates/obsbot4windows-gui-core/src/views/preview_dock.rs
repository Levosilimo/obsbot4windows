use crate::layout::Layout;
use crate::model::{Hit, RectF, abbreviate};
use crate::overlay;
use crate::painter::{TextAlign, TextStyle};
use crate::preview::PreviewState;
use crate::theme::{RADIUS_CARD, RADIUS_CONTROL};
use crate::view::View;

use super::preview_card::PreviewCard;

pub struct PreviewDock;

impl PreviewDock {
    pub fn draw(view: &mut View<'_>, layout: &Layout) {
        let Some(rect) = layout.preview_dock else {
            return;
        };
        Self::draw_card(view, rect);
    }

    fn draw_card(view: &mut View<'_>, rect: RectF) {
        view.fill_round(rect, RADIUS_CARD, view.pal.card);
        view.stroke_round(rect, RADIUS_CARD, view.pal.border, 1.0);

        let state = view.state.preview.state;
        view.text(
            RectF::new(rect.x + 14.0, rect.y + 12.0, rect.w - 70.0, 22.0),
            "Live preview",
            TextStyle::new(14.0, 650),
            view.pal.text,
            TextAlign::Left,
        );
        view.button(
            Hit::PreviewDockToggle,
            RectF::new(rect.x + rect.w - 58.0, rect.y + 12.0, 44.0, 22.0),
            "Hide",
            false,
        );
        view.text(
            RectF::new(rect.x + 14.0, rect.y + 36.0, rect.w - 28.0, 16.0),
            state.label(),
            TextStyle::new(10.0, 550),
            view.pal.muted,
            TextAlign::Left,
        );

        let inner_x = rect.x + 14.0;
        let inner_w = rect.w - 28.0;
        let actions = RectF::new(inner_x, rect.y + 58.0, inner_w, 26.0);
        let button_w = (actions.w - 12.0) / 3.0;
        view.button(
            Hit::PreviewStart,
            RectF::new(actions.x, actions.y, button_w, actions.h),
            PreviewCard::start_label(state),
            true,
        );
        view.button(
            Hit::PreviewStop,
            RectF::new(actions.x + button_w + 6.0, actions.y, button_w, actions.h),
            PreviewCard::stop_label(state),
            false,
        );
        view.button(
            Hit::OpenPreview,
            RectF::new(
                actions.x + (button_w + 6.0) * 2.0,
                actions.y,
                button_w,
                actions.h,
            ),
            "Open",
            false,
        );

        let frame = RectF::new(inner_x, rect.y + 96.0, inner_w, (inner_w * 0.75).round());
        view.fill_round(frame, RADIUS_CONTROL, view.pal.pad);
        Self::frame(view, frame, state);
        Self::footer(view, frame, rect);
    }

    fn frame(view: &mut View<'_>, frame: RectF, state: PreviewState) {
        let preview = view.state.preview.clone();
        if preview.has_frame() && state == PreviewState::Running {
            let draw_rect = overlay::contain_rect(preview.size, frame);
            view.preview_frame(&preview.pixels, preview.size, preview.seq, draw_rect);
            if view.state.overlay.visible
                && let Some(target_box) = overlay::target_box_norm(view.state)
            {
                let rect = overlay::norm_to_px(target_box, draw_rect);
                view.stroke_round(rect, RADIUS_CONTROL, view.pal.amber, 1.5);
            }
            PreviewCard::live_badge(view, frame, preview.stalled);
            PreviewCard::format_badge(view, frame, &preview.format_line());
            return;
        }
        let (title, detail, color) = match state {
            PreviewState::Error => (
                "Preview error",
                preview
                    .message
                    .as_deref()
                    .map(crate::errors::friendly_camera_error)
                    .unwrap_or_default(),
                view.pal.red,
            ),
            PreviewState::Unavailable => (
                "Preview unavailable",
                preview
                    .message
                    .as_deref()
                    .map(crate::errors::friendly_camera_error)
                    .unwrap_or_default(),
                view.pal.red,
            ),
            PreviewState::Conflict => {
                let apps = if preview.conflict_apps.is_empty() {
                    preview
                        .message
                        .as_deref()
                        .map(crate::errors::friendly_camera_error)
                        .unwrap_or_default()
                } else {
                    preview.conflict_apps.join(", ")
                };
                ("Camera in use", apps, view.pal.amber)
            }
            PreviewState::Asleep => (
                "Camera asleep",
                preview
                    .message
                    .as_deref()
                    .map(crate::errors::friendly_camera_error)
                    .unwrap_or_else(|| "Wake the camera before starting the preview.".into()),
                view.pal.amber,
            ),
            PreviewState::Starting => (
                "Opening Media Foundation preview…",
                preview.message.clone().unwrap_or_default(),
                view.pal.muted,
            ),
            PreviewState::Stopping => ("Stopping preview…", String::new(), view.pal.muted),
            PreviewState::Idle => (
                "Preview stopped",
                "Start preview to watch changes live while you edit.".into(),
                view.pal.muted,
            ),
            PreviewState::Running => (
                "Waiting for the first frame…",
                preview.message.clone().unwrap_or_default(),
                view.pal.muted,
            ),
        };
        let y = frame.y + frame.h * 0.32;
        view.text(
            RectF::new(frame.x + 10.0, y, frame.w - 20.0, 20.0),
            title,
            TextStyle::new(11.0, 600),
            color,
            TextAlign::Center,
        );
        if !detail.is_empty() {
            view.text(
                RectF::new(frame.x + 12.0, y + 20.0, frame.w - 24.0, 40.0),
                &abbreviate(&detail, 46),
                TextStyle::new(9.5, 450),
                view.pal.muted,
                TextAlign::Center,
            );
        }
    }

    fn footer(view: &mut View<'_>, frame: RectF, rect: RectF) {
        let preview = &view.state.preview;
        let line = if preview.state == PreviewState::Running {
            if let Some(message) = &preview.message {
                abbreviate(message, 50)
            } else if preview.stalled {
                format!(
                    "Stalled · last frame {} ms ago",
                    preview.last_frame_age_ms.unwrap_or_default()
                )
            } else {
                format!(
                    "{} · {:.1} fps · drop {}",
                    preview
                        .format
                        .as_ref()
                        .map(|format| format.line())
                        .unwrap_or_else(|| "Streaming".into()),
                    preview.measured_fps,
                    preview.dropped_frames
                )
            }
        } else {
            abbreviate(preview.state.label(), 50)
        };
        view.text(
            RectF::new(frame.x, frame.y + frame.h + 10.0, frame.w, 16.0),
            &line,
            TextStyle::new(9.5, 550),
            if preview.stalled || preview.state == PreviewState::Error {
                view.pal.red
            } else if preview.state == PreviewState::Running {
                view.pal.green
            } else {
                view.pal.muted
            },
            TextAlign::Left,
        );
        let hint = RectF::new(
            frame.x,
            frame.y + frame.h + 32.0,
            frame.w,
            (rect.y + rect.h - (frame.y + frame.h + 32.0) - 10.0).max(16.0),
        );
        view.text(
            hint,
            "Stays live while you edit other screens.",
            TextStyle::new(9.0, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }
}
