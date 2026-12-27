#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PreviewState {
    #[default]
    Idle,
    Starting,
    Running,
    Stopping,
    Asleep,
    Conflict,
    Unavailable,
    Error,
}

impl PreviewState {
    pub fn as_str(self) -> &'static str {
        match self {
            PreviewState::Idle => "idle",
            PreviewState::Starting => "starting",
            PreviewState::Running => "running",
            PreviewState::Stopping => "stopping",
            PreviewState::Asleep => "asleep",
            PreviewState::Conflict => "conflict",
            PreviewState::Unavailable => "unavailable",
            PreviewState::Error => "error",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PreviewState::Idle => "Idle",
            PreviewState::Starting => "Starting",
            PreviewState::Running => "Live",
            PreviewState::Stopping => "Stopping",
            PreviewState::Asleep => "Asleep",
            PreviewState::Conflict => "Camera in use",
            PreviewState::Unavailable => "Unavailable",
            PreviewState::Error => "Error",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            PreviewState::Starting | PreviewState::Running | PreviewState::Stopping
        )
    }

    pub fn is_blocked(self) -> bool {
        matches!(
            self,
            PreviewState::Asleep
                | PreviewState::Conflict
                | PreviewState::Unavailable
                | PreviewState::Error
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewFormatData {
    pub width: u32,
    pub height: u32,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
    pub media_type: String,
}

impl PreviewFormatData {
    pub fn fps(&self) -> f64 {
        if self.frame_rate_den == 0 {
            return 0.0;
        }
        f64::from(self.frame_rate_num) / f64::from(self.frame_rate_den)
    }

    pub fn line(&self) -> String {
        format!(
            "{}×{} · {:.0} fps · {}",
            self.width,
            self.height,
            self.fps(),
            self.media_type
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewSnapshotData {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewData {
    pub available: bool,
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
    pub seq: u64,
    pub state: PreviewState,
    pub message: Option<String>,
    pub format: Option<PreviewFormatData>,
    pub frames: u64,
    pub emitted_frames: u64,
    pub dropped_frames: u64,
    pub errors: u64,
    pub measured_fps: f64,
    pub last_frame_age_ms: Option<u64>,
    pub stalled: bool,
    pub first_frame_ms: Option<u64>,
    pub first_frame_timeout_ms: u64,
    pub conflict_apps: Vec<String>,
    pub snapshot: Option<PreviewSnapshotData>,
    pub snapshot_error: Option<String>,
}

impl Default for PreviewData {
    fn default() -> Self {
        PreviewData {
            available: true,
            pixels: Vec::new(),
            size: (0, 0),
            seq: 0,
            state: PreviewState::Idle,
            message: None,
            format: None,
            frames: 0,
            emitted_frames: 0,
            dropped_frames: 0,
            errors: 0,
            measured_fps: 0.0,
            last_frame_age_ms: None,
            stalled: false,
            first_frame_ms: None,
            first_frame_timeout_ms: 5000,
            conflict_apps: Vec::new(),
            snapshot: None,
            snapshot_error: None,
        }
    }
}

impl PreviewData {
    pub fn has_frame(&self) -> bool {
        !self.pixels.is_empty() && self.size.0 > 0 && self.size.1 > 0
    }

    pub fn format_line(&self) -> String {
        self.format
            .as_ref()
            .map(PreviewFormatData::line)
            .unwrap_or_else(|| "No format yet".into())
    }

    pub fn is_active(&self) -> bool {
        self.state.is_active()
    }

    pub fn can_snapshot(&self) -> bool {
        self.state == PreviewState::Running && self.frames > 0
    }

    pub fn snapshot_gate(&self) -> Option<&'static str> {
        if self.can_snapshot() {
            None
        } else if self.state == PreviewState::Starting || self.state == PreviewState::Running {
            Some("Waiting for the first frame")
        } else {
            Some("Start the preview first")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PreviewData, PreviewFormatData, PreviewState};

    #[test]
    fn native_ui_preview_reports_frame_and_format() {
        let mut preview = PreviewData::default();
        assert!(!preview.has_frame());
        assert_eq!(preview.format_line(), "No format yet");
        preview.pixels = vec![1, 2, 3, 4];
        preview.size = (1, 1);
        preview.state = PreviewState::Running;
        preview.frames = 1;
        preview.format = Some(PreviewFormatData {
            width: 640,
            height: 480,
            frame_rate_num: 30,
            frame_rate_den: 1,
            media_type: "YUY2".into(),
        });
        assert!(preview.has_frame());
        assert_eq!(preview.format_line(), "640×480 · 30 fps · YUY2");
        assert_eq!(preview.state.label(), "Live");
        assert!(preview.can_snapshot());
    }

    #[test]
    fn snapshot_gate_waits_for_first_frame_when_starting() {
        let mut preview = PreviewData {
            state: PreviewState::Starting,
            ..Default::default()
        };
        assert_eq!(preview.snapshot_gate(), Some("Waiting for the first frame"));
        preview.state = PreviewState::Idle;
        assert_eq!(preview.snapshot_gate(), Some("Start the preview first"));
        preview.state = PreviewState::Running;
        preview.frames = 1;
        assert_eq!(preview.snapshot_gate(), None);
    }
}
