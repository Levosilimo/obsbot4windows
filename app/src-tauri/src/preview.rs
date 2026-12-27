use crate::bridge::BridgeError;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use obsbot_windows::preview::{
    MfPreviewSource, MockPreviewSource, PreviewConfig, PreviewError, PreviewEvent,
    PreviewEventSink, PreviewFormat, PreviewFrame, PreviewManager, PreviewSnapshot,
    PreviewSourceFactory, PreviewState, PreviewStatus, WindowsPreviewSource, encode_png,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
pub struct PreviewFormatReply {
    pub width: u32,
    pub height: u32,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
    pub media_type: String,
    pub fps: f64,
}

impl From<&PreviewFormat> for PreviewFormatReply {
    fn from(format: &PreviewFormat) -> Self {
        PreviewFormatReply {
            width: format.width,
            height: format.height,
            frame_rate_num: format.frame_rate_num,
            frame_rate_den: format.frame_rate_den,
            media_type: format.media_type.clone(),
            fps: format.fps(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewStatusReply {
    pub state: &'static str,
    pub message: Option<String>,
    pub format: Option<PreviewFormatReply>,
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
    pub can_snapshot: bool,
    pub snapshot_reason: Option<String>,
}

impl From<PreviewStatus> for PreviewStatusReply {
    fn from(status: PreviewStatus) -> Self {
        let can_snapshot = status.state == PreviewState::Running && status.frames > 0;
        let snapshot_reason = if can_snapshot {
            None
        } else if status.state == PreviewState::Running || status.state == PreviewState::Starting {
            Some("Waiting for the first frame".to_string())
        } else {
            Some("Preview is not running".to_string())
        };
        PreviewStatusReply {
            state: status.state.as_str(),
            message: status.message,
            format: status.format.as_ref().map(PreviewFormatReply::from),
            source_opened: status.source_opened,
            device_present: status.device_present,
            frames: status.frames,
            emitted_frames: status.emitted_frames,
            dropped_frames: status.dropped_frames,
            errors: status.errors,
            measured_fps: status.measured_fps,
            last_frame_age_ms: status.last_frame_age_ms,
            stalled: status.stalled,
            first_frame_ms: status.first_frame_ms,
            first_frame_timeout_ms: status.first_frame_timeout_ms,
            conflict_apps: status.conflict_apps,
            can_snapshot,
            snapshot_reason,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewFrameReply {
    pub image: String,
    pub width: u32,
    pub height: u32,
    pub sequence: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewSnapshotReply {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

impl From<PreviewSnapshot> for PreviewSnapshotReply {
    fn from(snapshot: PreviewSnapshot) -> Self {
        PreviewSnapshotReply {
            path: snapshot.path.to_string_lossy().into_owned(),
            width: snapshot.width,
            height: snapshot.height,
        }
    }
}

pub struct PreviewController {
    manager: PreviewManager,
    snapshots_dir: PathBuf,
}

impl PreviewController {
    pub fn new(app: &AppHandle, fake: bool, snapshots_dir: PathBuf) -> Self {
        let emit_app = app.clone();
        let sink: PreviewEventSink = Arc::new(move |event| match event {
            PreviewEvent::Status(status) => {
                let _ = emit_app.emit("preview-status", PreviewStatusReply::from(status));
            }
            PreviewEvent::Frame(frame) => {
                let source = PreviewFrame {
                    width: frame.width,
                    height: frame.height,
                    rgba: frame.rgba,
                };
                if let Ok(png) = encode_png(&source) {
                    let reply = PreviewFrameReply {
                        image: format!("data:image/png;base64,{}", STANDARD.encode(png)),
                        width: frame.width,
                        height: frame.height,
                        sequence: frame.sequence,
                    };
                    let _ = emit_app.emit("preview-frame", reply);
                }
            }
        });
        let factory: PreviewSourceFactory = if fake {
            Arc::new(|| Box::new(MockPreviewSource::new()) as Box<dyn WindowsPreviewSource>)
        } else {
            Arc::new(|| Box::new(MfPreviewSource::new()) as Box<dyn WindowsPreviewSource>)
        };
        let manager = PreviewManager::new(factory, sink, PreviewConfig::default());
        PreviewController {
            manager,
            snapshots_dir,
        }
    }

    pub fn status(&self) -> PreviewStatusReply {
        PreviewStatusReply::from(self.manager.status())
    }

    pub fn start(&self) -> PreviewStatusReply {
        PreviewStatusReply::from(self.manager.start())
    }

    pub fn stop(&self) -> PreviewStatusReply {
        PreviewStatusReply::from(self.manager.stop())
    }

    pub fn note_asleep(&self, message: impl Into<String>) -> PreviewStatusReply {
        PreviewStatusReply::from(self.manager.note_asleep(message))
    }

    pub fn clear_blocked(&self) -> PreviewStatusReply {
        PreviewStatusReply::from(self.manager.clear_blocked())
    }

    pub fn note_conflict(&self, apps: Vec<String>) -> PreviewStatusReply {
        PreviewStatusReply::from(self.manager.note_conflict(apps))
    }

    pub fn snapshot(&self) -> Result<PreviewSnapshotReply, BridgeError> {
        self.manager
            .snapshot(&self.snapshots_dir)
            .map(PreviewSnapshotReply::from)
            .map_err(preview_failure)
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self.manager.status().state,
            PreviewState::Starting | PreviewState::Running | PreviewState::Stopping
        )
    }

    pub fn stop_if_active(&self) -> PreviewStatusReply {
        if self.is_active() {
            self.stop()
        } else {
            self.status()
        }
    }
}

fn preview_failure(error: PreviewError) -> BridgeError {
    BridgeError::new(error.code(), error.message())
}

#[cfg(test)]
mod tests {
    use super::*;
    use obsbot_windows::preview::PreviewState;

    fn status() -> PreviewStatus {
        PreviewStatus {
            state: PreviewState::Running,
            message: None,
            format: Some(PreviewFormat {
                width: 640,
                height: 480,
                frame_rate_num: 30,
                frame_rate_den: 1,
                media_type: "YUY2".into(),
            }),
            source_opened: true,
            device_present: true,
            frames: 12,
            emitted_frames: 10,
            dropped_frames: 2,
            errors: 0,
            measured_fps: 29.8,
            last_frame_age_ms: Some(16),
            stalled: false,
            first_frame_ms: Some(84),
            first_frame_timeout_ms: 5000,
            conflict_apps: Vec::new(),
        }
    }

    #[test]
    fn status_reply_reports_health_and_snapshot_gate() {
        let reply = PreviewStatusReply::from(status());
        assert_eq!(reply.state, "running");
        assert!(reply.can_snapshot);
        assert_eq!(reply.snapshot_reason, None);
        let format = reply.format.expect("format");
        assert_eq!((format.width, format.height), (640, 480));
        assert_eq!(format.media_type, "YUY2");
        let idle = PreviewStatusReply::from(PreviewStatus {
            state: PreviewState::Idle,
            ..status()
        });
        assert!(!idle.can_snapshot);
        assert_eq!(
            idle.snapshot_reason.as_deref(),
            Some("Preview is not running")
        );
        let starting = PreviewStatusReply::from(PreviewStatus {
            state: PreviewState::Starting,
            frames: 0,
            ..status()
        });
        assert!(!starting.can_snapshot);
        assert_eq!(
            starting.snapshot_reason.as_deref(),
            Some("Waiting for the first frame")
        );
    }

    #[test]
    fn snapshot_reply_carries_path_and_dimensions() {
        let reply = PreviewSnapshotReply::from(PreviewSnapshot {
            path: "C:\\snapshots\\snapshot-1.png".into(),
            width: 640,
            height: 480,
        });
        assert_eq!(reply.path, "C:\\snapshots\\snapshot-1.png");
        assert_eq!((reply.width, reply.height), (640, 480));
    }
}
