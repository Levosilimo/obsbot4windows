use obsbot4windows_gui_core::host::Host;
use obsbot4windows_gui_core::layout::Layout;
use obsbot4windows_gui_core::model::{Effect, Hit, RectF, State};
use obsbot4windows_gui_core::painter::{Painter, TextAlign, TextStyle};
use obsbot4windows_gui_core::preview::PreviewData;
use obsbot4windows_gui_core::theme::Color;
use obsbot4windows_gui_core::view::View;
use obsbot4windows_gui_core::views::draw_views;
use std::path::PathBuf;

struct MockPainter {
    shapes: usize,
    labels: Vec<String>,
    frames: usize,
    last_frame: Option<(u32, u32, u64)>,
}

impl MockPainter {
    fn new() -> Self {
        Self {
            shapes: 0,
            labels: Vec::new(),
            frames: 0,
            last_frame: None,
        }
    }
}

impl Painter for MockPainter {
    fn fill_round(&mut self, _rect: RectF, _radius: f32, _color: Color) {
        self.shapes += 1;
    }

    fn stroke_round(&mut self, _rect: RectF, _radius: f32, _color: Color, _width: f32) {
        self.shapes += 1;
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
        _rect: RectF,
        value: &str,
        _style: TextStyle,
        _color: Color,
        _align: TextAlign,
    ) {
        self.labels.push(value.to_string());
    }

    fn measure_text(&mut self, value: &str, style: TextStyle) -> (f32, f32) {
        (
            value.chars().count() as f32 * style.size * 0.55,
            style.size * 1.4,
        )
    }

    fn preview_frame(&mut self, _pixels: &[u8], size: (u32, u32), seq: u64, _rect: RectF) {
        self.frames += 1;
        self.last_frame = Some((size.0, size.1, seq));
    }
}

struct MockHost {
    events: Vec<String>,
    clipboard: Option<String>,
}

impl MockHost {
    fn new() -> Self {
        Self {
            events: Vec::new(),
            clipboard: None,
        }
    }

    fn apply(&mut self, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::ThemeChanged(dark) => self.apply_theme(*dark),
                Effect::PreviewStart => self.start_preview(),
                Effect::PreviewStop => self.stop_preview(),
                Effect::Redraw => self.request_redraw(),
            }
        }
    }
}

impl Host for MockHost {
    fn apply_theme(&mut self, dark: bool) {
        self.events.push(format!("theme:{dark}"));
    }

    fn start_preview(&mut self) {
        self.events.push("preview:start".into());
    }

    fn stop_preview(&mut self) {
        self.events.push("preview:stop".into());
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

#[test]
fn native_ui_mock_backend_renders_all_views_in_both_themes() {
    for light in [false, true] {
        let mut painter = MockPainter::new();
        let mut state = State::new(light);
        let preview = PreviewData {
            pixels: vec![10, 20, 30, 255],
            size: (1, 1),
            seq: 7,
            format: Some("640×480 · 30 fps · YUY2".into()),
            enabled: true,
            ..Default::default()
        };
        let layout = Layout::for_client(1180.0, 820.0);
        {
            let mut view = View::new(&mut painter, &mut state, &preview);
            draw_views(&mut view, &layout);
        }
        assert!(painter.shapes > 50);
        assert!(painter.labels.iter().any(|label| label == "Overview"));
        assert!(painter.labels.iter().any(|label| label == "Camera preview"));
        assert!(painter.labels.iter().any(|label| label == "Gimbal pad"));
        assert_eq!(painter.frames, 1);
        assert_eq!(painter.last_frame, Some((1, 1, 7)));
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::Sleep));
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::Refresh));
        assert!(state.hits.iter().any(|(hit, _)| *hit == Hit::Theme));
        assert!(state.gimbal_pad.w > 0.0);
    }
}

#[test]
fn native_ui_mock_backend_receives_effects_and_services() {
    let mut host = MockHost::new();
    let mut state = State::new(false);
    state.gimbal_pad = RectF::new(500.0, 500.0, 236.0, 236.0);
    let sleep = RectF::new(300.0, 0.0, 100.0, 30.0);
    state.hits.push((Hit::Sleep, sleep));
    let effects = state.pointer_down(350.0, 10.0);
    host.apply(&effects);
    assert!(host.events.contains(&"preview:stop".to_string()));
    state.press_key('L');
    host.apply(&state.press_key('x'));
    host.set_clipboard_text("native clipboard");
    assert_eq!(host.clipboard_text(), Some("native clipboard".to_string()));
    assert!(host.choose_file().is_some());
    assert!(host.save_file().is_some());
}
