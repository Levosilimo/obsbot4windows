use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub const DEFAULT_FRAME_RATE_NUM: u32 = 30;
pub const DEFAULT_FRAME_RATE_DEN: u32 = 1;
pub const DEFAULT_WIDTH: u32 = 640;
pub const DEFAULT_HEIGHT: u32 = 480;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewState {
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewError {
    Asleep(String),
    Conflict(Vec<String>),
    Unavailable(String),
    Timeout(String),
    Io(String),
}

impl PreviewError {
    pub fn message(&self) -> String {
        match self {
            PreviewError::Asleep(message)
            | PreviewError::Unavailable(message)
            | PreviewError::Timeout(message)
            | PreviewError::Io(message) => message.clone(),
            PreviewError::Conflict(apps) => {
                format!(
                    "another application is using the camera: {}",
                    apps.join(", ")
                )
            }
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            PreviewError::Asleep(_) => "preview_asleep",
            PreviewError::Conflict(_) => "preview_conflict",
            PreviewError::Unavailable(_) => "preview_unavailable",
            PreviewError::Timeout(_) => "preview_timeout",
            PreviewError::Io(_) => "preview_io",
        }
    }
}

impl fmt::Display for PreviewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for PreviewError {}

impl From<std::io::Error> for PreviewError {
    fn from(error: std::io::Error) -> Self {
        PreviewError::Io(error.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
    pub media_type: String,
}

impl PreviewFormat {
    pub fn fps(&self) -> f64 {
        if self.frame_rate_den == 0 {
            return 0.0;
        }
        f64::from(self.frame_rate_num) / f64::from(self.frame_rate_den)
    }

    pub fn key(&self) -> String {
        format!(
            "{}x{}@{}/{}:{}",
            self.width, self.height, self.frame_rate_num, self.frame_rate_den, self.media_type
        )
    }

    pub fn label(&self) -> String {
        format!(
            "{}×{} · {:.0} fps · {}",
            self.width,
            self.height,
            self.fps(),
            self.media_type
        )
    }
}

impl Default for PreviewFormat {
    fn default() -> Self {
        PreviewFormat {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            frame_rate_num: DEFAULT_FRAME_RATE_NUM,
            frame_rate_den: DEFAULT_FRAME_RATE_DEN,
            media_type: "MOCK".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFrameEvent {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PreviewEvent {
    Status(Box<PreviewStatus>),
    Frame(PreviewFrameEvent),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewStatus {
    pub state: PreviewState,
    pub message: Option<String>,
    pub format: Option<PreviewFormat>,
    pub formats: Vec<PreviewFormat>,
    pub default_format_key: String,
    pub requested_format_key: String,
    pub source_opened: bool,
    pub device_present: bool,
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewSnapshot {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
}

pub trait WindowsPreviewSource: Send {
    fn open(&mut self) -> Result<PreviewFormat, PreviewError>;
    fn read_frame(&mut self, cancel: &AtomicBool) -> Result<Option<PreviewFrame>, PreviewError>;
    fn close(&mut self);

    fn set_requested_format(&mut self, _key: &str) {}

    fn available_formats(&self) -> Vec<PreviewFormat> {
        Vec::new()
    }

    fn default_format_key(&self) -> String {
        String::new()
    }
}

pub type PreviewSourceFactory = Arc<dyn Fn() -> Box<dyn WindowsPreviewSource> + Send + Sync>;
pub type PreviewEventSink = Arc<dyn Fn(PreviewEvent) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct PreviewConfig {
    pub first_frame_timeout: Duration,
    pub stale_after: Duration,
    pub ui_interval: Duration,
    pub fps_window: Duration,
    pub status_interval: Duration,
    pub idle_poll: Duration,
}

impl Default for PreviewConfig {
    fn default() -> Self {
        PreviewConfig {
            first_frame_timeout: Duration::from_secs(5),
            stale_after: Duration::from_millis(1500),
            ui_interval: Duration::from_millis(66),
            fps_window: Duration::from_secs(2),
            status_interval: Duration::from_millis(250),
            idle_poll: Duration::from_millis(5),
        }
    }
}
