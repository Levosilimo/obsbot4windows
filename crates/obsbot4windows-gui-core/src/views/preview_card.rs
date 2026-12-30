use crate::layout::Layout;
use crate::model::{Hit, RectF, abbreviate};
use crate::overlay::{self, DegRect, FrameMapping, NormRect, OverlayHandle, OverlayTarget};
use crate::painter::{TextAlign, TextStyle};
use crate::preview::{PreviewData, PreviewState};
use crate::theme::{CONTENT_RIGHT_MARGIN, CONTENT_X, Color, RADIUS_CONTROL};
use crate::view::View;

pub struct PreviewWorkspace;

impl PreviewWorkspace {
    pub fn draw(view: &mut View<'_>, layout: &Layout) {
        let x = CONTENT_X;
        let content_w = layout.content_w;
        view.state.scroll_rect = RectF::default();
        view.state.scroll_max = 0.0;
        view.text(
            RectF::new(x, 12.0, (content_w - 390.0).max(120.0), 30.0),
            "Live Preview",
            TextStyle::new(21.0, 700),
            view.pal.text,
            TextAlign::Left,
        );
        view.text(
            RectF::new(x, 42.0, (content_w - 120.0).max(120.0), 18.0),
            "Preview, snapshot and the visual zone and hand editor.",
            TextStyle::new(10.5, 450),
            view.pal.muted,
            TextAlign::Left,
        );
        view.button(
            Hit::Refresh,
            RectF::new(x + content_w - 94.0, 12.0, 94.0, 28.0),
            "Refresh",
            false,
        );
        let dock_label = if view.state.preview_dock_collapsed {
            "Show dock"
        } else {
            "Hide dock"
        };
        view.button(
            Hit::PreviewDockToggle,
            RectF::new(x + content_w - 94.0 - 8.0 - 108.0, 12.0, 108.0, 28.0),
            dock_label,
            false,
        );
        let pause_label = if view.state.pause_preview_inactive {
            "Pause inactive: On"
        } else {
            "Pause inactive: Off"
        };
        view.button(
            Hit::PreviewPauseInactiveToggle,
            RectF::new(
                x + content_w - 94.0 - 8.0 - 108.0 - 8.0 - 158.0,
                12.0,
                158.0,
                28.0,
            ),
            pause_label,
            view.state.pause_preview_inactive,
        );
        let card = RectF::new(
            x,
            86.0,
            content_w,
            (layout.client_h - 86.0 - CONTENT_RIGHT_MARGIN).max(160.0),
        );
        PreviewCard::draw(view, card);
    }
}

pub struct PreviewCard;

impl PreviewCard {
    pub fn start_label(state: PreviewState) -> &'static str {
        match state {
            PreviewState::Conflict => "Start anyway",
            PreviewState::Error | PreviewState::Unavailable => "Retry",
            _ => "Start",
        }
    }

    pub fn stop_label(state: PreviewState) -> &'static str {
        match state {
            PreviewState::Conflict
            | PreviewState::Asleep
            | PreviewState::Unavailable
            | PreviewState::Error => "Cancel",
            _ => "Stop",
        }
    }

    pub fn draw(view: &mut View<'_>, rect: RectF) {
        let state = view.state.preview.state;
        view.card(rect, "Camera preview", Some(state.label()));
        let actions = RectF::new(rect.x + 16.0, rect.y + 38.0, rect.w - 32.0, 26.0);
        let button_w = (actions.w - 16.0) / 3.0;
        let start_label = Self::start_label(state);
        let stop_label = Self::stop_label(state);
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
        Self::toolbar(view, rect);
        Self::format_row(view, rect);

        let frame = Self::frame_rect(rect);
        view.fill_round(frame, RADIUS_CONTROL, view.pal.pad);
        let preview = view.state.preview.clone();
        let overlay = view.state.overlay.clone();
        let mapping = view.state.overlay_mapping();
        let displays: Vec<(OverlayTarget, DegRect, bool)> = OverlayTarget::all()
            .into_iter()
            .filter_map(|target| {
                view.state
                    .overlay_display(target)
                    .map(|(rect, draft)| (target, rect, draft))
            })
            .collect();
        let target_box = overlay::target_box_norm(view.state);
        let pose = view.state.pan.zip(view.state.tilt);
        let return_markers: Vec<((f32, f32), Color)> = [
            ("zone.return", view.pal.amber),
            ("hand.return", view.pal.green),
        ]
        .into_iter()
        .filter_map(|(path, color)| {
            overlay::return_pose_point(view.state, path).map(|point| (point, color))
        })
        .collect();
        let zoom_text = view
            .state
            .field("zoom.factor")
            .map(|field| field.value_text());
        let legend = if !overlay.visible {
            Some("overlay hidden".to_string())
        } else if let Some((rect, draft)) = view.state.overlay_display(overlay.target) {
            Some(format!(
                "{} {}{} · approx",
                overlay.target.label(),
                rect.text(),
                if draft { " draft" } else { " readback" }
            ))
        } else {
            Some(format!("{} readback unavailable", overlay.target.label()))
        };
        Self::frame(
            view,
            frame,
            &preview,
            state,
            &overlay,
            mapping,
            &displays,
            target_box,
            pose,
            &return_markers,
            zoom_text,
        );
        Self::status(view, frame, &preview, legend.as_deref());
        Self::stats(view, frame, &preview);
        Self::snapshot(view, frame, &preview);
    }

    pub fn frame_rect(rect: RectF) -> RectF {
        let frame_h = (rect.h - 124.0 - 82.0).max(148.0);
        RectF::new(rect.x + 16.0, rect.y + 124.0, rect.w - 32.0, frame_h)
    }

    fn format_row(view: &mut View<'_>, rect: RectF) {
        let preview = view.state.preview.clone();
        let x = rect.x + 16.0;
        let right = rect.x + rect.w - 16.0;
        let y = rect.y + 96.0;
        view.text(
            RectF::new(x, y + 4.0, 44.0, 16.0),
            "Format",
            TextStyle::new(9.0, 600),
            view.pal.muted,
            TextAlign::Left,
        );
        let button_w = (right - (x + 46.0)).clamp(180.0, 360.0);
        let label = format!("{} ▾", preview.button_label());
        let open = view
            .state
            .context_menu
            .as_ref()
            .is_some_and(|menu| menu.target == Hit::PreviewFormatMenu);
        view.button(
            Hit::PreviewFormatMenu,
            RectF::new(x + 46.0, y, button_w, 24.0),
            &label,
            open,
        );
    }

    fn toolbar(view: &mut View<'_>, rect: RectF) {
        let overlay = view.state.overlay.clone();
        let active_dirty = view.state.overlay_draft_dirty(overlay.target);
        let waiting = view.state.overlay_waiting_readback(overlay.target);
        let inner_w = rect.w - 32.0;
        let widths = [64.0_f32, 40.0, 40.0, 48.0, 44.0, 48.0];
        let gap = 4.0_f32;
        let total: f32 = widths.iter().sum::<f32>() + gap * (widths.len() - 1) as f32;
        let mut x = rect.x + 16.0 + ((inner_w - total) * 0.5).max(0.0);
        let y = rect.y + 68.0;
        let labels = [
            if overlay.visible { "Overlay" } else { "Show" },
            "Zone",
            "Hand",
            if waiting { "Wait" } else { "Apply" },
            "Reset",
            "Cancel",
        ];
        let hits = [
            Hit::OverlayToggle,
            Hit::OverlaySelect(OverlayTarget::Zone),
            Hit::OverlaySelect(OverlayTarget::Hand),
            Hit::OverlayApply,
            Hit::OverlayReset,
            Hit::OverlayCancel,
        ];
        for (index, (width, label)) in widths.iter().zip(labels).enumerate() {
            let primary = match hits[index] {
                Hit::OverlayToggle => overlay.visible,
                Hit::OverlaySelect(target) => overlay.target == target,
                Hit::OverlayApply => active_dirty && !waiting,
                _ => false,
            };
            view.button(hits[index], RectF::new(x, y, *width, 24.0), label, primary);
            x += width + gap;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn frame(
        view: &mut View<'_>,
        frame: RectF,
        preview: &PreviewData,
        state: PreviewState,
        overlay_state: &crate::overlay::OverlayState,
        mapping: FrameMapping,
        displays: &[(OverlayTarget, DegRect, bool)],
        target_box: Option<NormRect>,
        pose: Option<(f32, f32)>,
        return_markers: &[((f32, f32), Color)],
        zoom_text: Option<String>,
    ) {
        if preview.has_frame() && state == PreviewState::Running {
            let draw_rect = overlay::contain_rect(preview.size, frame);
            view.state.overlay.layer = draw_rect;
            view.state.overlay.preview_size = preview.size;
            view.preview_frame(&preview.pixels, preview.size, preview.seq, draw_rect);
            if overlay_state.visible {
                Self::overlay_layer(
                    view,
                    draw_rect,
                    overlay_state,
                    mapping,
                    displays,
                    target_box,
                    pose,
                    return_markers,
                    zoom_text,
                );
            }
            Self::live_badge(view, frame, preview.stalled);
            Self::format_badge(view, frame, &preview.format_line());
            return;
        }
        view.state.overlay.layer = RectF::default();
        view.state.overlay.preview_size = (0, 0);
        let (title, detail, color) = match state {
            PreviewState::Error => (
                "Preview error".to_string(),
                preview
                    .message
                    .as_deref()
                    .map(crate::errors::friendly_camera_error)
                    .unwrap_or_default(),
                view.pal.red,
            ),
            PreviewState::Unavailable => (
                "Preview unavailable".to_string(),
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
                ("Camera in use".to_string(), apps, view.pal.amber)
            }
            PreviewState::Asleep => (
                "Camera asleep".to_string(),
                preview
                    .message
                    .as_deref()
                    .map(crate::errors::friendly_camera_error)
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
            PreviewState::Idle => (
                "Preview stopped".to_string(),
                "Start preview to edit visually; numeric fields still work".to_string(),
                view.pal.muted,
            ),
            PreviewState::Running => (
                "Waiting for the first frame…".to_string(),
                preview.message.clone().unwrap_or_default(),
                view.pal.muted,
            ),
        };
        let y = frame.y + 46.0;
        view.text(
            RectF::new(frame.x + 10.0, y, frame.w - 20.0, 22.0),
            &title,
            TextStyle::new(11.5, 600),
            color,
            TextAlign::Center,
        );
        if !detail.is_empty() {
            let detail = abbreviate(&detail, 58);
            view.text(
                RectF::new(frame.x + 12.0, y + 22.0, frame.w - 24.0, 38.0),
                &detail,
                TextStyle::new(10.0, 450),
                view.pal.muted,
                TextAlign::Center,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn overlay_layer(
        view: &mut View<'_>,
        layer: RectF,
        overlay_state: &crate::overlay::OverlayState,
        mapping: FrameMapping,
        displays: &[(OverlayTarget, DegRect, bool)],
        target_box: Option<NormRect>,
        pose: Option<(f32, f32)>,
        return_markers: &[((f32, f32), Color)],
        zoom_text: Option<String>,
    ) {
        if let Some(target_box) = target_box {
            let rect = overlay::norm_to_px(target_box, layer);
            view.stroke_round(rect, RADIUS_CONTROL, view.pal.amber, 1.5);
        }
        if let Some((pan, tilt)) = pose {
            let (nx, ny) = mapping.point_norm_from_deg(pan, tilt);
            let x = layer.x + nx * layer.w;
            let y = layer.y + ny * layer.h;
            view.line((x - 7.0, y), (x + 7.0, y), view.pal.text, 1.5);
            view.line((x, y - 7.0), (x, y + 7.0), view.pal.text, 1.5);
            view.ring((x, y), 5.0, view.pal.text, 1.5);
        }
        for (point, color) in return_markers {
            let (nx, ny) = mapping.point_norm_from_deg(point.0, point.1);
            let x = layer.x + nx * layer.w;
            let y = layer.y + ny * layer.h;
            view.ring((x, y), 3.5, *color, 1.5);
        }
        for (target, rect, draft) in displays {
            let px = overlay::norm_to_px(mapping.norm_from_deg(*rect), layer);
            let active = *target == overlay_state.target;
            let color = if *draft {
                view.pal.accent_hover
            } else if active {
                view.pal.accent
            } else {
                view.pal.green
            };
            view.stroke_round(px, RADIUS_CONTROL, color, if active { 2.0 } else { 1.0 });
        }
        if let Some((_, rect, _)) = displays
            .iter()
            .find(|(target, _, _)| *target == overlay_state.target)
        {
            let px = overlay::norm_to_px(mapping.norm_from_deg(*rect), layer);
            for (handle, hit) in overlay::handle_hit_rects(px, 12.0) {
                let visible = RectF::new(hit.x + 1.5, hit.y + 1.5, 9.0, 9.0);
                view.fill_round(visible, RADIUS_CONTROL, view.pal.white);
                view.stroke_round(visible, RADIUS_CONTROL, view.pal.accent, 1.5);
                view.register_hit(Hit::OverlayGrip(handle), hit);
            }
            view.register_hit(Hit::OverlayGrip(OverlayHandle::Move), px);
            for (target, rect, _) in displays {
                if *target != overlay_state.target {
                    let other = overlay::norm_to_px(mapping.norm_from_deg(*rect), layer);
                    view.register_hit(Hit::OverlaySelect(*target), other);
                }
            }
        }
        if let Some(zoom_text) = zoom_text {
            let chip = RectF::new(layer.x + layer.w - 56.0, layer.y + 4.0, 52.0, 18.0);
            view.fill_round(chip, RADIUS_CONTROL, view.pal.sidebar);
            view.text(
                RectF::new(chip.x + 4.0, chip.y + 2.0, chip.w - 8.0, 14.0),
                &abbreviate(&format!("Zoom {zoom_text}"), 12),
                TextStyle::new(8.5, 600),
                view.pal.text,
                TextAlign::Center,
            );
        }
    }

    pub(super) fn live_badge(view: &mut View<'_>, frame: RectF, stalled: bool) {
        let live = RectF::new(frame.x + 10.0, frame.y + 10.0, 68.0, 22.0);
        let (bg, color, label) = if stalled {
            (view.pal.red_soft, view.pal.red, "STALLED")
        } else {
            (view.pal.green_soft, view.pal.green, "LIVE")
        };
        view.fill_round(live, RADIUS_CONTROL, bg);
        view.circle((live.x + 12.0, live.y + 11.0), 3.0, color);
        view.text(
            RectF::new(live.x + 20.0, live.y + 4.0, live.w - 24.0, 16.0),
            label,
            TextStyle::new(9.5, 700),
            color,
            TextAlign::Left,
        );
    }

    pub(super) fn format_badge(view: &mut View<'_>, frame: RectF, format: &str) {
        let info = RectF::new(frame.x + 10.0, frame.y + frame.h - 32.0, 196.0, 22.0);
        view.fill_round(info, RADIUS_CONTROL, view.pal.sidebar);
        view.text(
            RectF::new(info.x + 8.0, info.y + 4.0, info.w - 16.0, 16.0),
            &abbreviate(format, 34),
            TextStyle::new(9.5, 550),
            view.pal.text,
            TextAlign::Left,
        );
    }

    fn status(
        view: &mut View<'_>,
        frame: RectF,
        preview: &PreviewData,
        overlay_legend: Option<&str>,
    ) {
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
                abbreviate(&crate::errors::friendly_camera_error(message), 58),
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
            let text = match overlay_legend {
                Some(legend) => format!("Streaming · {legend}"),
                None => "Streaming".to_string(),
            };
            (text, green)
        } else {
            (preview.state.label().into(), muted)
        };
        view.text(
            RectF::new(frame.x, frame.y + frame.h + 10.0, frame.w, 16.0),
            &text,
            TextStyle::new(9.5, 550),
            color,
            TextAlign::Left,
        );
    }

    fn stats(view: &mut View<'_>, frame: RectF, preview: &PreviewData) {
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
            RectF::new(frame.x, frame.y + frame.h + 26.0, frame.w, 16.0),
            &stats,
            TextStyle::new(9.0, 450),
            view.pal.muted,
            TextAlign::Left,
        );
    }

    fn snapshot(view: &mut View<'_>, frame: RectF, preview: &PreviewData) {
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
            RectF::new(frame.x, frame.y + frame.h + 42.0, frame.w, 16.0),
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
