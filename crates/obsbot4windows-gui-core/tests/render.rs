use obsbot_proto::description::Description;
use obsbot_proto::{Device, HelloOk, RevState, State as ProtoState, Support, Usb};
use obsbot4windows_gui_core::host::Host;
use obsbot4windows_gui_core::layout::Layout;
use obsbot4windows_gui_core::model::{Effect, Hit, RectF, State, UiCommand};
use obsbot4windows_gui_core::painter::{Painter, TextAlign, TextStyle};
use obsbot4windows_gui_core::preview::{PreviewData, PreviewFormatData, PreviewState};
use obsbot4windows_gui_core::theme::{Color, RADIUS_DIALOG, TOGGLE_RADIUS};
use obsbot4windows_gui_core::view::View;
use obsbot4windows_gui_core::views::draw_views;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;

struct MockPainter {
    shapes: usize,
    radii: Vec<f32>,
    labels: Vec<String>,
    texts: Vec<(RectF, String, TextStyle, TextAlign)>,
    frames: usize,
    last_frame: Option<(u32, u32, u64)>,
}

impl MockPainter {
    fn new() -> Self {
        Self {
            shapes: 0,
            radii: Vec::new(),
            labels: Vec::new(),
            texts: Vec::new(),
            frames: 0,
            last_frame: None,
        }
    }
}

impl Painter for MockPainter {
    fn fill_round(&mut self, _rect: RectF, radius: f32, _color: Color) {
        self.shapes += 1;
        self.radii.push(radius);
    }

    fn stroke_round(&mut self, _rect: RectF, radius: f32, _color: Color, _width: f32) {
        self.shapes += 1;
        self.radii.push(radius);
    }

    fn circle(&mut self, _center: (f32, f32), _radius: f32, _color: Color) {
        self.shapes += 1;
    }

    fn ring(&mut self, _center: (f32, f32), _radius: f32, _color: Color, _width: f32) {
        self.shapes += 1;
    }

    fn line(&mut self, _from: (f32, f32), _to: (f32, f32), _color: Color, _width: f32) {
        self.shapes += 1;
    }

    fn text(
        &mut self,
        rect: RectF,
        value: &str,
        style: TextStyle,
        _color: Color,
        align: TextAlign,
    ) {
        self.labels.push(value.to_string());
        self.texts.push((rect, value.to_string(), style, align));
    }

    fn measure_text(&mut self, value: &str, style: TextStyle) -> (f32, f32) {
        (
            value.chars().count() as f32 * style.size * 0.55,
            style.size * 1.4,
        )
    }

    fn push_clip(&mut self, _rect: RectF) {}

    fn pop_clip(&mut self) {}

    fn preview_frame(&mut self, _pixels: &[u8], size: (u32, u32), seq: u64, _rect: RectF) {
        self.frames += 1;
        self.last_frame = Some((size.0, size.1, seq));
    }
}

struct MockHost {
    events: Vec<String>,
    clipboard: Option<String>,
    commands: Vec<UiCommand>,
}

impl MockHost {
    fn new() -> Self {
        Self {
            events: Vec::new(),
            clipboard: None,
            commands: Vec::new(),
        }
    }

    fn apply(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::ThemeChanged(dark) => self.apply_theme(*dark),
                Effect::PreviewStart { confirmed } => self.start_preview(*confirmed),
                Effect::PreviewStop => self.stop_preview(),
                Effect::PreviewSnapshot => self.snapshot_preview(),
                Effect::PreviewSetFormat { key } => {
                    self.events.push(format!("preview-format:{key}"));
                    self.request_redraw();
                }
                Effect::SetAutostart(enabled) => {
                    self.events.push(format!("autostart:{enabled}"));
                }
                Effect::PreferencesChanged => self.events.push("preferences-changed".into()),
                Effect::CompactModeChanged(compact) => {
                    self.events.push(format!("compact:{compact}"));
                }
                Effect::CopyText(text) => self.set_clipboard_text(text),
                Effect::OpenUrl(url) => self.events.push(format!("url:{url}")),
                Effect::ExportProfile => self.events.push("export-profile".into()),
                Effect::ImportProfile => self.events.push("import-profile".into()),
                Effect::ChooseSleepBackground { upload } => {
                    self.events.push(format!("sleep-background:{upload}"))
                }
                Effect::SaveCameraCheckReport(json) => {
                    self.events.push(format!("camera-check-report:{json}"))
                }
                Effect::ExportSupportBundle => self.events.push("support-bundle".into()),
                Effect::CheckForUpdates => self.events.push("check-updates".into()),
                Effect::InstallUpdate => self.events.push("install-update".into()),
                Effect::CaptureCardThumbnail { cache_key, .. } => {
                    self.events.push(format!("thumbnail:{cache_key}"));
                }
                Effect::ClearCardThumbnails => self.events.push("thumbnails-cleared".into()),
                Effect::Redraw => self.request_redraw(),
                Effect::Command(command) => self.commands.push(command.clone()),
            }
        }
    }
}

impl Host for MockHost {
    fn apply_theme(&mut self, dark: bool) {
        self.events.push(format!("theme:{dark}"));
    }

    fn start_preview(&mut self, confirmed: bool) {
        self.events.push(
            if confirmed {
                "preview:start-confirmed"
            } else {
                "preview:start"
            }
            .into(),
        );
    }

    fn stop_preview(&mut self) {
        self.events.push("preview:stop".into());
    }

    fn snapshot_preview(&mut self) {
        self.events.push("preview:snapshot".into());
    }

    fn request_redraw(&mut self) {
        self.events.push("redraw".into());
    }

    fn clipboard_text(&self) -> Option<String> {
        self.clipboard.clone()
    }

    fn set_clipboard_text(&mut self, text: &str) {
        self.clipboard = Some(text.to_string());
    }

    fn choose_file(&mut self) -> Option<PathBuf> {
        Some(PathBuf::from("C:/mock/input.json"))
    }

    fn save_file(&mut self) -> Option<PathBuf> {
        Some(PathBuf::from("C:/mock/output.json"))
    }
}

pub fn description() -> Description {
    obsbot_device::models::tiny2lite::description::description()
}

pub fn proto_state() -> ProtoState {
    let mut state = ProtoState::new(true);
    state.set("asleep", json!(false));
    state.set("on_air.active", json!(false));
    state.set("on_air.apps", json!([]));
    state.set("gimbal.pan", json!(37.2));
    state.set("gimbal.tilt", json!(-12.4));
    state.set("tracking.mode", json!("normal"));
    state.set("tracking.target.detected", json!(false));
    state.set("image.brightness", json!(55));
    state.set("image.frame_rate", json!(30));
    state.set("framing.auto_zoom", json!(true));
    state.set("exposure.mode", json!("manual"));
    state.set("exposure.time", json!(7800));
    state.set("zoom.field_of_view", json!("wide"));
    state.set("usb.name", json!("OBSBOT Tiny 2 Lite"));
    state
}

pub fn device() -> Device {
    Device {
        id: "sn:test".into(),
        name: "OBSBOT Tiny 2 Lite".into(),
        model: "tiny2lite".into(),
        support: Support::Tested,
        serial: None,
        firmware: Some("6.2.5.3".into()),
        video_node: None,
        available: true,
        replaced_by: None,
        leased_by: None,
        usb: Usb {
            vendor: "3564".into(),
            product: "fef9".into(),
            product_name: None,
            bcd_device: "0510".into(),
            path: "1-2".into(),
            serial_present: false,
            interfaces: Vec::new(),
            extension_units: Vec::new(),
        },
        description: description(),
    }
}

pub fn connected_state(light: bool) -> State {
    let mut state = State::new(light);
    let device = device();
    let mut states = BTreeMap::new();
    states.insert(
        device.id.clone(),
        RevState {
            rev: 13,
            state: proto_state(),
        },
    );
    state.apply_hello(&HelloOk {
        protocol: 2,
        daemon: "test".into(),
        devices: vec![device],
        states,
    });
    state
}

fn select_panel(state: &mut State, id: &str) {
    let index = state
        .panels
        .iter()
        .position(|panel| panel.id == id)
        .unwrap_or_else(|| panic!("missing panel {id}"));
    state.apply_panel_hit(Hit::Nav(index));
}

#[test]
fn overview_actions_open_live_preview_and_gimbal_workspaces() {
    let mut state = connected_state(false);
    let layout = Layout::for_client(1180.0, 820.0);
    assert_eq!(
        state.panel().map(|panel| panel.id.as_str()),
        Some("overview")
    );
    let effects = state.activate_hit(Hit::OpenPreview);
    assert!(effects.contains(&Effect::Redraw));
    assert_eq!(
        state.panel().map(|panel| panel.id.as_str()),
        Some("preview")
    );
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(painter.labels.iter().any(|label| label == "Live Preview"));
    assert!(painter.labels.iter().any(|label| label == "Camera preview"));
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStart));
    assert!(!state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStop));
    assert!(
        !state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::PreviewSnapshot)
    );
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::OverlayToggle));
    assert!(state.hits.iter().any(|(hit, _)| *hit
        == Hit::OverlaySelect(obsbot4windows_gui_core::overlay::OverlayTarget::Zone)));
    let overview = state
        .panels
        .iter()
        .position(|panel| panel.id == "overview")
        .expect("overview");
    state.apply_panel_hit(Hit::Nav(overview));
    let effects = state.activate_hit(Hit::OpenGimbal);
    assert!(effects.contains(&Effect::Redraw));
    assert_eq!(state.panel().map(|panel| panel.id.as_str()), Some("gimbal"));
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(painter.labels.iter().any(|label| label == "Gimbal pad"));
    assert!(state.gimbal_pad.w > 0.0 && state.gimbal_pad.h > 0.0);
    assert!(
        state
            .a11y_hits
            .iter()
            .any(|(hit, _, _)| *hit == Hit::GimbalPad)
    );
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::Center));
}

#[test]
fn native_ui_mock_backend_renders_all_views_in_both_themes() {
    for light in [false, true] {
        let mut painter = MockPainter::new();
        let mut state = connected_state(light);
        state.set_clock_ms(4200);
        state.record_shell_event("render activity");
        state.preview = PreviewData {
            pixels: vec![10, 20, 30, 255],
            size: (1, 1),
            seq: 7,
            state: PreviewState::Running,
            frames: 7,
            measured_fps: 30.0,
            first_frame_ms: Some(174),
            format: Some(PreviewFormatData {
                width: 640,
                height: 480,
                frame_rate_num: 30,
                frame_rate_den: 1,
                media_type: "YUY2".into(),
            }),
            ..Default::default()
        };
        let layout = Layout::for_client(1180.0, 820.0);
        {
            let mut view = View::new(&mut painter, &mut state);
            draw_views(&mut view, &layout);
        }
        assert!(painter.shapes > 50);
        assert!(!painter.radii.is_empty());
        for radius in &painter.radii {
            assert!(
                *radius <= RADIUS_DIALOG || (*radius - TOGGLE_RADIUS).abs() < 0.01,
                "unexpected geometry radius {radius}"
            );
        }
        assert!(painter.labels.iter().any(|label| label == "Overview"));
        assert!(painter.labels.iter().any(|label| label == "Camera status"));
        assert!(
            painter
                .labels
                .iter()
                .any(|label| label == "Recent activity")
        );
        assert!(
            painter
                .labels
                .iter()
                .any(|label| label.contains("render activity"))
        );
        assert!(painter.labels.iter().any(|label| label == "Support bundle"));
        assert!(!painter.labels.iter().any(|label| label == "Camera preview"));
        assert!(!painter.labels.iter().any(|label| label == "Gimbal pad"));
        assert!(painter.labels.iter().any(|label| label.contains("55")));
        assert!(painter.labels.iter().any(|label| label.contains("6.2.5.3")));
        assert!(
            painter
                .labels
                .iter()
                .any(|label| label.contains("3564:fef9"))
        );
        assert_eq!(painter.frames, 0);
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::Sleep));
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::Refresh));
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::Theme));
        assert!(
            state
                .hits
                .iter()
                .any(|(hit, _)| *hit == Hit::ExportSupportBundle)
        );
        assert!(!state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStop));
        assert!(!state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStart));
        assert!(
            !state
                .hits
                .iter()
                .any(|(hit, _)| *hit == Hit::PreviewSnapshot)
        );
        assert_eq!(state.gimbal_pad.w, 0.0);
        assert!(state.brightness_slider.w > 0.0);

        select_panel(&mut state, "preview");
        let mut painter = MockPainter::new();
        {
            let mut view = View::new(&mut painter, &mut state);
            draw_views(&mut view, &layout);
        }
        assert!(painter.labels.iter().any(|label| label == "Live Preview"));
        assert!(painter.labels.iter().any(|label| label == "Camera preview"));
        assert!(
            painter
                .labels
                .iter()
                .any(|label| label.contains("640×480 · 30 fps · YUY2"))
        );
        assert_eq!(painter.frames, 1);
        assert_eq!(painter.last_frame, Some((1, 1, 7)));
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStop));
        assert!(
            state
                .hits
                .iter()
                .any(|(hit, _)| *hit == Hit::PreviewSnapshot)
        );
        assert!(!state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStart));

        select_panel(&mut state, "gimbal");
        let mut painter = MockPainter::new();
        {
            let mut view = View::new(&mut painter, &mut state);
            draw_views(&mut view, &layout);
        }
        assert!(painter.labels.iter().any(|label| label == "Gimbal pad"));
        assert!(painter.labels.iter().any(|label| label.contains("37.2")));
        assert!(state.gimbal_pad.w > 0.0);
    }
}

#[test]
fn native_ui_mock_backend_receives_real_protocol_commands() {
    let mut host = MockHost::new();
    let mut state = connected_state(false);
    state.gimbal_pad = RectF::new(500.0, 500.0, 236.0, 236.0);
    let sleep = RectF::new(300.0, 0.0, 100.0, 30.0);
    state.hits.push((Hit::Sleep, sleep));
    let effects = state.pointer_down(350.0, 10.0);
    host.apply(&effects);
    assert_eq!(
        host.commands,
        vec![UiCommand::Act {
            action: "sleep".into(),
            params: json!({})
        }]
    );
    let effects = state.press_key('L');
    host.apply(&effects);
    host.apply(&state.press_key('x'));
    assert!(host.events.iter().any(|event| event == "theme:false"));
    host.set_clipboard_text("native clipboard");
    assert_eq!(host.clipboard_text(), Some("native clipboard".to_string()));
    assert!(host.choose_file().is_some());
    assert!(host.save_file().is_some());
}

#[test]
fn native_ui_protocol_values_drive_display_and_units() {
    let mut painter = MockPainter::new();
    let mut state = connected_state(false);
    let layout = Layout::for_client(1180.0, 820.0);
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    let labels = &painter.labels;
    assert!(
        labels
            .iter()
            .any(|label| label.contains("Firmware 6.2.5.3"))
    );
    assert!(!labels.iter().any(|label| label.contains("rev 13")));
    assert!(labels.iter().any(|label| label.contains("7800 µs")));
    assert!(labels.iter().any(|label| label.contains("30 fps")));
    assert!(labels.iter().any(|label| label == "Camera controls"));
    assert!(labels.iter().any(|label| label == "Brightness"));
    assert!(labels.iter().any(|label| label == "55"));
    assert!(labels.iter().any(|label| label.contains("Normal")));
    assert!(
        !labels.iter().any(|label| label.contains("image.brightness")
            || label.contains("image.frame_rate")
            || label.contains("framing.auto_zoom")
            || label.contains("exposure.time")),
        "overview controls must not expose raw protocol paths inline"
    );
    assert!(
        !labels
            .iter()
            .any(|label| label.contains("Unread") || label.contains("unread")),
        "overview must not report unread leaves as a status item"
    );
    select_panel(&mut state, "gimbal");
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    let labels = &painter.labels;
    assert!(labels.iter().any(|label| label.contains("37.2 deg")));
    assert!(labels.iter().any(|label| label.contains("-12.4 deg")));
}

#[test]
fn native_ui_preview_card_reports_states_conflict_stalls_and_snapshot() {
    let layout = Layout::for_client(1180.0, 820.0);

    let mut painter = MockPainter::new();
    let mut state = connected_state(false);
    select_panel(&mut state, "preview");
    state.preview.state = PreviewState::Conflict;
    state.preview.conflict_apps = vec!["obs64.exe".into(), "chrome.exe".into()];
    state.preview.message = Some("another application is using the camera".into());
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(painter.labels.iter().any(|label| label == "Start anyway"));
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("obs64.exe, chrome.exe"))
    );
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStart));
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStop));
    assert!(
        !state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::PreviewSnapshot)
    );

    let mut painter = MockPainter::new();
    let mut state = connected_state(false);
    select_panel(&mut state, "preview");
    state.preview.state = PreviewState::Running;
    state.preview.stalled = true;
    state.preview.frames = 57;
    state.preview.measured_fps = 30.0;
    state.preview.last_frame_age_ms = Some(1556);
    state.preview.first_frame_ms = Some(174);
    state.preview.dropped_frames = 2;
    state.preview.pixels = vec![10, 20, 30, 255];
    state.preview.size = (1, 1);
    state.preview.seq = 9;
    state.preview.format = Some(PreviewFormatData {
        width: 640,
        height: 480,
        frame_rate_num: 30,
        frame_rate_den: 1,
        media_type: "YUY2".into(),
    });
    state.preview.snapshot = Some(obsbot4windows_gui_core::preview::PreviewSnapshotData {
        path: "C:\\Users\\test\\snapshots\\snapshot-172.png".into(),
        width: 640,
        height: 480,
    });
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(painter.labels.iter().any(|label| label == "STALLED"));
    assert!(painter.labels.iter().any(|label| label.contains("Stalled")));
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Frames 57 · 30.0 fps"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Snapshot 640×480"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("snapshot-172.png"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("640×480 · 30 fps · YUY2"))
    );

    let mut painter = MockPainter::new();
    let mut state = connected_state(false);
    select_panel(&mut state, "preview");
    state.preview.state = PreviewState::Error;
    state.preview.message = Some("the camera did not deliver a frame within 5000 ms".into());
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(painter.labels.iter().any(|label| label == "Preview error"));
    assert!(painter.labels.iter().any(|label| label == "Retry"));
    assert!(painter.labels.iter().any(|label| label.contains("5000 ms")));
}

#[test]
fn preview_overlays_and_visual_zone_editor_drag_apply_readback() {
    use obsbot4windows_gui_core::model::Drag;
    use obsbot4windows_gui_core::overlay::{OverlayHandle, OverlayTarget};
    let mut state = connected_state(false);
    let mut proto = proto_state();
    proto.set("tracking.target.detected", json!(true));
    proto.set(
        "tracking.target.box",
        json!({"left": 0.2, "top": 0.3, "right": 0.6, "bottom": 0.8}),
    );
    proto.set("zone.area.pan", json!({"min": -100.0, "max": 80.0}));
    proto.set("zone.area.tilt", json!({"min": -30.0, "max": 40.0}));
    proto.set("hand.area.pan", json!({"min": -45.0, "max": 45.0}));
    proto.set("hand.area.tilt", json!({"min": -20.0, "max": 20.0}));
    proto.set("zoom.factor", json!(1.5));
    proto.set(
        "zone.return",
        json!({"pan": -20.0, "tilt": 10.0, "zoom": 1.0}),
    );
    proto.set(
        "hand.return",
        json!({"pan": 20.0, "tilt": -10.0, "zoom": 1.0}),
    );
    proto.set("gimbal.pan", json!(0.0));
    proto.set("gimbal.tilt", json!(10.0));
    state.apply_state("sn:test", 14, &proto);
    state.preview = PreviewData {
        pixels: vec![10, 20, 30, 255],
        size: (640, 480),
        seq: 3,
        state: PreviewState::Running,
        frames: 3,
        measured_fps: 30.0,
        first_frame_ms: Some(180),
        format: Some(PreviewFormatData {
            width: 640,
            height: 480,
            frame_rate_num: 30,
            frame_rate_den: 1,
            media_type: "YUY2".into(),
        }),
        ..Default::default()
    };
    let mapping = state.overlay_mapping();
    assert_eq!(mapping.pan_min, -150.0);
    assert_eq!(mapping.tilt_max, 90.0);
    assert_eq!(
        state.overlay_readback(OverlayTarget::Zone).unwrap().pan_min,
        -100.0
    );
    let target_box = obsbot4windows_gui_core::overlay::target_box_norm(&state).expect("target box");
    assert!((target_box.left - 0.2).abs() < 0.001);
    assert!((target_box.bottom - 0.8).abs() < 0.001);
    assert_eq!(
        obsbot4windows_gui_core::overlay::return_pose_point(&state, "zone.return"),
        Some((-20.0, 10.0))
    );
    assert_eq!(
        obsbot4windows_gui_core::overlay::return_pose_point(&state, "hand.return"),
        Some((20.0, -10.0))
    );

    select_panel(&mut state, "preview");
    let layout = Layout::for_client(1180.0, 820.0);
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(painter.frames == 1);
    let layer = state.overlay.layer;
    let card = RectF::new(
        layout.content.x,
        86.0,
        layout.content_w,
        (layout.client_h - 86.0 - obsbot4windows_gui_core::theme::CONTENT_RIGHT_MARGIN).max(160.0),
    );
    let frame = obsbot4windows_gui_core::views::preview_card::PreviewCard::frame_rect(card);
    assert!(layer.x > frame.x && layer.x + layer.w < frame.x + frame.w);
    assert!((layer.h - frame.h).abs() < 0.01);
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Streaming · Zone pan -100.0..80.0°"))
    );
    assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::OverlayToggle));
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::OverlaySelect(OverlayTarget::Hand))
    );
    let top_left_hit = state
        .hits
        .iter()
        .find(|(hit, _)| *hit == Hit::OverlayGrip(OverlayHandle::TopLeft))
        .map(|(_, rect)| *rect)
        .expect("top-left handle hit");
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::OverlayGrip(OverlayHandle::Move))
    );
    assert!(
        state
            .a11y_hits
            .iter()
            .any(|(hit, _, disabled)| { *hit == Hit::OverlayApply && *disabled })
    );
    assert!(
        state
            .hit_disabled_reason(Hit::OverlayApply)
            .unwrap_or_default()
            .contains("no area changes")
    );

    let cx = top_left_hit.x + top_left_hit.w * 0.5;
    let cy = top_left_hit.y + top_left_hit.h * 0.5;
    let effects = state.pointer_down(cx, cy);
    assert!(effects.contains(&Effect::Redraw));
    assert_eq!(state.drag, Some(Drag::Overlay));
    let start = *state
        .overlay
        .drafts
        .get(&OverlayTarget::Zone)
        .expect("draft");
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::Command(_)))
    );
    let effects = state.pointer_move(cx + 30.0, cy + 10.0);
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::Command(_)))
    );
    let moved = *state
        .overlay
        .drafts
        .get(&OverlayTarget::Zone)
        .expect("draft");
    assert!(moved.pan_min > start.pan_min);
    assert!(moved.tilt_max < start.tilt_max);
    let effects = state.pointer_up();
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::Command(_)))
    );
    assert!(state.drag.is_none());
    assert!(state.overlay_draft_dirty(OverlayTarget::Zone));
    assert!(state.hit_disabled_reason(Hit::OverlayApply).is_none());

    let effects = state.activate_hit(Hit::OverlayApply);
    let commands: Vec<&UiCommand> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Command(command) => Some(command),
            _ => None,
        })
        .collect();
    assert_eq!(commands.len(), 2);
    match commands[0] {
        UiCommand::Set { path, value } => {
            assert_eq!(path, "zone.area.pan");
            let min = value["min"].as_f64().unwrap();
            let max = value["max"].as_f64().unwrap();
            assert!(min < max && min >= -150.0 && max <= 150.0);
            assert!((min - f64::from(moved.pan_min)).abs() < 0.051);
            assert!((max - f64::from(moved.pan_max)).abs() < 0.051);
        }
        other => panic!("unexpected command {other:?}"),
    }
    match commands[1] {
        UiCommand::Set { path, value } => {
            assert_eq!(path, "zone.area.tilt");
            let min = value["min"].as_f64().unwrap();
            let max = value["max"].as_f64().unwrap();
            assert!(min < max && min >= -70.0 && max <= 90.0);
        }
        other => panic!("unexpected command {other:?}"),
    }
    assert!(state.overlay_waiting_readback(OverlayTarget::Zone));
    assert!(
        state
            .hit_disabled_reason(Hit::OverlayApply)
            .unwrap_or_default()
            .contains("waiting for readback")
    );
    let finished = commands[0].clone();
    state.apply_command_finished(&finished, Err("refused".into()));
    assert!(!state.overlay_waiting_readback(OverlayTarget::Zone));
    assert!(state.overlay_draft_dirty(OverlayTarget::Zone));
    let retry = state.activate_hit(Hit::OverlayApply);
    let retry_commands: Vec<&UiCommand> = retry
        .iter()
        .filter_map(|effect| match effect {
            Effect::Command(command) => Some(command),
            _ => None,
        })
        .collect();
    assert_eq!(retry_commands.len(), 2);
    let first = retry_commands[0].clone();
    state.apply_command_finished(&first, Ok(()));
    let second = retry_commands[1].clone();
    state.apply_command_finished(&second, Ok(()));
    assert!(state.overlay_waiting_readback(OverlayTarget::Zone));

    proto.set(
        "zone.area.pan",
        json!({"min": moved.pan_min, "max": moved.pan_max}),
    );
    proto.set(
        "zone.area.tilt",
        json!({"min": moved.tilt_min, "max": moved.tilt_max}),
    );
    state.apply_state("sn:test", 15, &proto);
    assert!(!state.overlay_waiting_readback(OverlayTarget::Zone));
    assert!(!state.overlay.drafts.contains_key(&OverlayTarget::Zone));
    let readback = state.overlay_readback(OverlayTarget::Zone).unwrap();
    assert!((readback.pan_min - moved.pan_min).abs() < 0.05);

    state.activate_hit(Hit::OverlaySelect(OverlayTarget::Hand));
    assert_eq!(state.overlay.target, OverlayTarget::Hand);
    let hand_before = state.overlay_readback(OverlayTarget::Hand).unwrap();
    state.focus = Some(Hit::OverlayGrip(OverlayHandle::TopLeft));
    let _ = state.key_input(0x24);
    let nudged = *state
        .overlay
        .drafts
        .get(&OverlayTarget::Hand)
        .expect("hand draft");
    assert!((nudged.pan_min - (hand_before.pan_min - 1.0)).abs() < 0.11);
    let _ = state.key_input_mod(0x24, true);
    let nudged = *state
        .overlay
        .drafts
        .get(&OverlayTarget::Hand)
        .expect("hand draft");
    assert!((nudged.pan_min - (hand_before.pan_min - 6.0)).abs() < 0.11);

    let effects = state.activate_hit(Hit::OverlayReset);
    assert!(effects.contains(&Effect::Redraw));
    assert!(!state.overlay.drafts.contains_key(&OverlayTarget::Hand));

    let effects = state.overlay_handle_down(OverlayHandle::Move, layer.x + 30.0, layer.y + 30.0);
    assert!(effects.contains(&Effect::Redraw));
    assert!(state.overlay.drafts.contains_key(&OverlayTarget::Hand));
    let _ = state.pointer_up();
    let _ = state.key_input(0x1B);
    assert!(state.overlay.drafts.is_empty());

    assert_eq!(state.overlay.target, OverlayTarget::Hand);
    let zone = obsbot4windows_gui_core::overlay::norm_to_px(
        mapping.norm_from_deg(state.overlay_readback(OverlayTarget::Zone).unwrap()),
        state.overlay.layer,
    );
    let (cx, cy) = (zone.x + zone.w * 0.5, zone.y + zone.h * 0.5);
    let _ = state.overlay_handle_down(OverlayHandle::Move, cx, cy);
    let effects = state.pointer_up();
    assert!(effects.contains(&Effect::Redraw));
    assert_eq!(state.overlay.target, OverlayTarget::Zone);
    assert!(state.overlay.drafts.is_empty());
    let _ = state.overlay_handle_down(OverlayHandle::Move, cx, cy);
    let _ = state.pointer_move(cx + 12.0, cy);
    let _ = state.pointer_up();
    assert_eq!(state.overlay.target, OverlayTarget::Zone);
    assert!(state.overlay_draft_dirty(OverlayTarget::Zone));
    let _ = state.overlay_reset();

    let effects = state.activate_hit(Hit::OverlayToggle);
    assert!(effects.contains(&Effect::Redraw));
    assert!(!state.overlay.visible);
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(
        state
            .hits
            .iter()
            .all(|(hit, _)| !matches!(hit, Hit::OverlayGrip(_)))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Streaming · overlay hidden"))
    );
    let _ = state.activate_hit(Hit::OverlayToggle);
    assert!(state.overlay.visible);

    state.preview.state = PreviewState::Idle;
    state.preview.frames = 0;
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert_eq!(state.overlay.layer, RectF::default());
    assert!(
        state
            .hits
            .iter()
            .all(|(hit, _)| !matches!(hit, Hit::OverlayGrip(_)))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Start preview to edit visually"))
    );
    assert!(
        state
            .hit_disabled_reason(Hit::OverlayApply)
            .unwrap_or_default()
            .contains("start preview")
    );
    assert!(
        state
            .hit_disabled_reason(Hit::OverlayGrip(OverlayHandle::Move))
            .unwrap_or_default()
            .contains("start preview")
    );
}

fn text_bounds(
    rect: RectF,
    value: &str,
    style: TextStyle,
    align: TextAlign,
    painter: &mut MockPainter,
) -> RectF {
    let (width, _) = painter.measure_text(value, style);
    let x = match align {
        TextAlign::Left => rect.x,
        TextAlign::Center => rect.x + (rect.w - width) / 2.0,
        TextAlign::Right => rect.x + rect.w - width,
    };
    RectF::new(x, rect.y, width.max(0.0), style.size)
}

fn rect_overlap_area(a: RectF, b: RectF) -> f32 {
    let left = a.x.max(b.x);
    let right = (a.x + a.w).min(b.x + b.w);
    let top = a.y.max(b.y);
    let bottom = (a.y + a.h).min(b.y + b.h);
    if right <= left || bottom <= top {
        0.0
    } else {
        (right - left) * (bottom - top)
    }
}

#[test]
fn layout_audit_flags_text_overlap_and_overflow_at_resized_windows() {
    let sizes = [
        (1180.0, 820.0),
        (1400.0, 900.0),
        (960.0, 680.0),
        (840.0, 600.0),
        (720.0, 520.0),
        (640.0, 420.0),
    ];
    for (width, height) in sizes {
        for light in [false, true] {
            let base = connected_state(light);
            let ids: Vec<usize> = (0..base.panels.len()).collect();
            for id in ids {
                let mut state = connected_state(light);
                state.apply_panel_hit(Hit::Nav(id));
                let mut painter = MockPainter::new();
                let layout = Layout::for_state(&state);
                {
                    let mut view = View::new(&mut painter, &mut state);
                    draw_views(&mut view, &layout);
                }
                let mut measured = MockPainter::new();
                let boxes: Vec<(RectF, String)> = painter
                    .texts
                    .iter()
                    .map(|(rect, value, style, align)| {
                        (
                            text_bounds(*rect, value, *style, *align, &mut measured),
                            value.clone(),
                        )
                    })
                    .collect();
                for (index, (rect, value, style, _)) in painter.texts.iter().enumerate() {
                    if value.is_empty() {
                        continue;
                    }
                    let (text_w, _) = measured.measure_text(value, *style);
                    assert!(
                        text_w <= rect.w + 0.5,
                        "text overflow at {width}x{height} panel {id}: '{value}' needs {text_w:.1} in {:.1}",
                        rect.w
                    );
                    for (_other_index, (other_rect, other_value)) in
                        boxes.iter().enumerate().skip(index + 1)
                    {
                        let overlap = rect_overlap_area(boxes[index].0, *other_rect);
                        assert!(
                            overlap < 0.5,
                            "text overlap at {width}x{height} panel {id}: '{value}' vs '{other_value}' overlap {overlap:.1} ({:?} vs {:?})",
                            boxes[index].0,
                            other_rect
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn sidebar_groups_collapse_expand_and_open_active_group() {
    let mut state = connected_state(false);
    let layout = Layout::for_client(1180.0, 820.0);
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    let camera_index = state
        .panels
        .iter()
        .position(|panel| panel.id == "image")
        .expect("image panel");
    let gimbal_index = state
        .panels
        .iter()
        .position(|panel| panel.id == "gimbal")
        .expect("gimbal panel");
    for group in 0..4 {
        assert!(
            state
                .hits
                .iter()
                .any(|(hit, _)| *hit == Hit::NavGroupToggle(group)),
            "group toggle {group} missing"
        );
    }
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::Nav(camera_index))
    );
    let _ = state.apply_panel_hit(Hit::NavGroupToggle(0));
    assert!(state.collapsed_nav_groups.contains("CAMERA"));
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(
        state
            .hits
            .iter()
            .all(|(hit, _)| *hit != Hit::Nav(camera_index))
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::NavGroupToggle(0))
    );
    let tree = obsbot4windows_gui_core::a11y::build_tree(&state);
    let label = tree
        .nodes
        .iter()
        .find(|(id, _)| {
            *id == obsbot4windows_gui_core::a11y::node_id_for_hit(Hit::NavGroupToggle(0))
        })
        .and_then(|(_, node)| node.label())
        .unwrap_or_default();
    assert_eq!(label, "Expand Camera group");
    let _ = state.apply_panel_hit(Hit::Nav(camera_index));
    assert!(!state.collapsed_nav_groups.contains("CAMERA"));
    let _ = state.apply_panel_hit(Hit::NavGroupToggle(1));
    assert!(state.collapsed_nav_groups.contains("TRACKING"));
    let _ = state.apply_panel_hit(Hit::Nav(gimbal_index));
    assert!(!state.collapsed_nav_groups.contains("TRACKING"));
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::Nav(gimbal_index))
    );
}

#[test]
fn narrow_layout_scrolls_sidebar_and_overview_by_pointer_region() {
    let mut state = connected_state(false);
    state.client_w = 640.0;
    state.client_h = 420.0;
    let layout = Layout::for_state(&state);
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(state.sidebar_scroll_max > 0.0);
    assert!(state.scroll_max > 0.0);
    state.pointer_move_at(40.0, 200.0, 10);
    state.scroll_by(90.0);
    assert!(state.sidebar_scroll > 0.0);
    assert_eq!(state.scroll, 0.0);
    state.pointer_move_at(400.0, 240.0, 20);
    state.scroll_by(90.0);
    assert!(state.scroll > 0.0);
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(
        painter
            .texts
            .iter()
            .any(|(_, value, _, _)| value == "Overview")
    );
}

#[test]
fn preview_dock_stays_visible_and_live_across_panels() {
    let mut state = connected_state(false);
    state.client_w = 1180.0;
    state.client_h = 820.0;
    state.preview.state = PreviewState::Running;
    state.preview.pixels = vec![1, 2, 3, 4];
    state.preview.size = (640, 480);
    state.preview.seq = 9;
    state.preview.frames = 4;
    state.preview.measured_fps = 30.0;
    let panels: Vec<(usize, String)> = state
        .panels
        .iter()
        .enumerate()
        .filter(|(_, panel)| panel.kind != obsbot4windows_gui_core::panels::PanelKind::Preview)
        .map(|(index, panel)| (index, panel.id.clone()))
        .collect();
    for (index, id) in panels {
        state.apply_panel_hit(Hit::Nav(index));
        state.scroll = 0.0;
        let layout = Layout::for_state(&state);
        let dock = layout
            .preview_dock
            .unwrap_or_else(|| panic!("dock missing on {id}"));
        assert!(layout.content.x + layout.content.w <= dock.x);
        let mut painter = MockPainter::new();
        {
            let mut view = View::new(&mut painter, &mut state);
            draw_views(&mut view, &layout);
        }
        assert!(painter.frames >= 1, "preview frame not drawn on {id}");
        assert!(
            painter.labels.iter().any(|label| label == "Live preview"),
            "dock title missing on {id}"
        );
        assert!(
            painter.labels.iter().any(|label| label == "Open"),
            "dock open action missing on {id}"
        );
        assert_eq!(state.preview.state, PreviewState::Running);
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::OpenPreview));
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::PreviewStop));
        assert!(
            state
                .hits
                .iter()
                .any(|(hit, _)| *hit == Hit::PreviewDockToggle)
        );
    }
    select_panel(&mut state, "overview");
    let layout = Layout::for_state(&state);
    assert!(layout.preview_dock.is_some());
    state.activate_hit(Hit::PreviewDockToggle);
    assert!(state.preview_dock_collapsed);
    assert!(Layout::for_state(&state).preview_dock.is_none());
    state.activate_hit(Hit::PreviewDockToggle);
    assert!(!state.preview_dock_collapsed);
    assert!(Layout::for_state(&state).preview_dock.is_some());
    state.preview.state = PreviewState::Idle;
    let effects = state.activate_hit(Hit::PreviewStart);
    assert!(effects.contains(&Effect::PreviewStart { confirmed: false }));
    select_panel(&mut state, "preview");
    assert!(Layout::for_state(&state).preview_dock.is_none());
    assert_eq!(state.preview.state, PreviewState::Idle);
}

#[test]
fn native_ui_preview_format_menu_emits_format_selection() {
    let layout = Layout::for_client(1180.0, 820.0);
    let mut state = connected_state(false);
    select_panel(&mut state, "preview");
    let format = |width, height, num, media_type: &str| PreviewFormatData {
        width,
        height,
        frame_rate_num: num,
        frame_rate_den: 1,
        media_type: media_type.into(),
    };
    state.preview.formats = vec![
        format(1280, 720, 30, "NV12"),
        format(1280, 720, 60, "NV12"),
        format(1280, 720, 30, "MJPG"),
        format(1920, 1080, 60, "NV12"),
        format(1920, 1080, 30, "MJPG"),
        format(3840, 2160, 30, "NV12"),
    ];
    state.preview.format = Some(format(1280, 720, 30, "NV12"));
    state.preview.default_format_key = "1280x720@30/1:NV12".into();
    let mut painter = MockPainter::new();
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(painter.labels.iter().any(|label| label == "Format"));
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("Auto · 1280×720 · 30 fps · NV12"))
    );
    assert!(
        !painter
            .labels
            .iter()
            .any(|label| label == "Auto" || label == "NV12" || label == "FPS")
    );
    assert!(
        state
            .hits
            .iter()
            .any(|(hit, _)| *hit == Hit::PreviewFormatMenu)
    );
    let effects = state.activate_hit(Hit::PreviewFormatMenu);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Redraw))
    );
    let menu = state.context_menu.as_ref().expect("format menu");
    assert_eq!(menu.target, Hit::PreviewFormatMenu);
    let labels: Vec<&str> = menu
        .entries
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert_eq!(
        labels,
        vec![
            "✓ Auto · 720p · 30 fps · NV12",
            "4K · 30 fps · NV12",
            "1080p · 60 fps · NV12",
            "1080p · 30 fps · MJPG",
            "720p · 60 fps · NV12",
            "720p · 30 fps · NV12",
        ]
    );
    let effects = state.activate_hit(Hit::ContextMenuItem(2));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::PreviewSetFormat { key } if key == "1920x1080@60/1:NV12"
    )));
    assert!(state.context_menu.is_none());
}
