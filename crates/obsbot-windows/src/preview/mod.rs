pub(crate) mod frame;
mod manager;
mod metrics;
mod mock;
mod types;

#[cfg(test)]
mod tests;

pub use frame::{encode_png, write_snapshot};
pub use manager::PreviewManager;
pub use metrics::LatestSlot;
pub use mock::MockPreviewSource;
pub use types::{
    DEFAULT_FRAME_RATE_DEN, DEFAULT_FRAME_RATE_NUM, DEFAULT_HEIGHT, DEFAULT_WIDTH, PreviewConfig,
    PreviewError, PreviewEvent, PreviewEventSink, PreviewFormat, PreviewFrame, PreviewFrameEvent,
    PreviewSnapshot, PreviewSourceFactory, PreviewState, PreviewStatus, WindowsPreviewSource,
};

#[cfg(windows)]
pub use crate::windows::preview::MfPreviewSource;
