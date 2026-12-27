use obsbot_windows::preview::{
    MfPreviewSource, MockPreviewSource, PreviewConfig, PreviewEvent, PreviewEventSink,
    PreviewManager, PreviewSourceFactory, PreviewState as WireState, PreviewStatus,
    WindowsPreviewSource,
};
use obsbot4windows_gui_core::preview::{
    PreviewData, PreviewFormatData, PreviewSnapshotData, PreviewState,
};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const PREVIEW_MESSAGE: u32 = WM_APP + 1;

#[derive(Default)]
struct Shared {
    status: Option<PreviewStatus>,
    frame: Option<(u64, u32, u32, Vec<u8>)>,
}

pub struct NativePreview {
    manager: PreviewManager,
    shared: Arc<Mutex<Shared>>,
    snapshots_dir: PathBuf,
}

impl NativePreview {
    pub fn new(hwnd: HWND, mock: bool, snapshots_dir: PathBuf) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let sink_shared = Arc::clone(&shared);
        let raw = hwnd.0 as isize;
        let sink: PreviewEventSink = Arc::new(move |event| {
            match event {
                PreviewEvent::Status(status) => {
                    lock(&sink_shared).status = Some(status);
                }
                PreviewEvent::Frame(frame) => {
                    lock(&sink_shared).frame =
                        Some((frame.sequence, frame.width, frame.height, frame.rgba));
                }
            }
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut c_void)),
                    PREVIEW_MESSAGE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
        let factory: PreviewSourceFactory = if mock {
            Arc::new(|| Box::new(MockPreviewSource::new()) as Box<dyn WindowsPreviewSource>)
        } else {
            Arc::new(|| Box::new(MfPreviewSource::new()) as Box<dyn WindowsPreviewSource>)
        };
        NativePreview {
            manager: PreviewManager::new(factory, sink, PreviewConfig::default()),
            shared,
            snapshots_dir,
        }
    }

    pub fn start(&self) {
        let _ = self.manager.start();
    }

    pub fn stop(&self) {
        let _ = self.manager.stop();
    }

    pub fn stop_if_active(&self) {
        if self.manager.is_active() {
            let _ = self.manager.stop();
        }
    }

    pub fn clear_blocked(&self) {
        let _ = self.manager.clear_blocked();
    }

    pub fn note_asleep(&self, message: impl Into<String>) {
        let _ = self.manager.note_asleep(message);
    }

    pub fn note_conflict(&self, apps: Vec<String>) {
        let _ = self.manager.note_conflict(apps);
    }

    pub fn note_unavailable(&self, message: impl Into<String>) {
        let _ = self.manager.note_unavailable(message);
    }

    pub fn is_active(&self) -> bool {
        self.manager.is_active()
    }

    pub fn current_state(&self) -> PreviewState {
        lock(&self.shared)
            .status
            .as_ref()
            .map(|status| map_state(status.state))
            .unwrap_or(PreviewState::Idle)
    }

    pub fn snapshot(&self) -> Result<PreviewSnapshotData, String> {
        self.manager
            .snapshot(&self.snapshots_dir)
            .map(|snapshot| PreviewSnapshotData {
                path: snapshot.path.to_string_lossy().into_owned(),
                width: snapshot.width,
                height: snapshot.height,
            })
            .map_err(|error| error.message())
    }

    pub fn sync_into(&self, preview: &mut PreviewData) {
        let shared = lock(&self.shared);
        if let Some(status) = &shared.status {
            apply_status(preview, status);
            if status.state == WireState::Running {
                if let Some((sequence, width, height, rgba)) = &shared.frame {
                    preview.seq = *sequence;
                    preview.size = (*width, *height);
                    preview.pixels = rgba.clone();
                }
            } else {
                preview.pixels.clear();
                preview.size = (0, 0);
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn map_state(state: WireState) -> PreviewState {
    match state {
        WireState::Idle => PreviewState::Idle,
        WireState::Starting => PreviewState::Starting,
        WireState::Running => PreviewState::Running,
        WireState::Stopping => PreviewState::Stopping,
        WireState::Asleep => PreviewState::Asleep,
        WireState::Conflict => PreviewState::Conflict,
        WireState::Unavailable => PreviewState::Unavailable,
        WireState::Error => PreviewState::Error,
    }
}

fn apply_status(preview: &mut PreviewData, status: &PreviewStatus) {
    preview.state = map_state(status.state);
    preview.message = status.message.clone();
    preview.format = status.format.as_ref().map(|format| PreviewFormatData {
        width: format.width,
        height: format.height,
        frame_rate_num: format.frame_rate_num,
        frame_rate_den: format.frame_rate_den,
        media_type: format.media_type.clone(),
    });
    preview.frames = status.frames;
    preview.emitted_frames = status.emitted_frames;
    preview.dropped_frames = status.dropped_frames;
    preview.errors = status.errors;
    preview.measured_fps = status.measured_fps;
    preview.last_frame_age_ms = status.last_frame_age_ms;
    preview.stalled = status.stalled;
    preview.first_frame_ms = status.first_frame_ms;
    preview.first_frame_timeout_ms = status.first_frame_timeout_ms;
    preview.conflict_apps = status.conflict_apps.clone();
}

#[cfg(test)]
mod tests {
    use super::{NativePreview, PreviewState};
    use obsbot4windows_gui_core::preview::PreviewData;
    use std::path::PathBuf;
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::HWND;

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "obsbot-native-preview-{name}-{}-{}",
            std::process::id(),
            Instant::now().elapsed().as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    fn wait_until(mut predicate: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if predicate() {
                return true;
            }
            thread::sleep(Duration::from_millis(10));
        }
        predicate()
    }

    fn mock(hwnd: HWND) -> NativePreview {
        NativePreview::new(hwnd, true, temp_dir("snapshot"))
    }

    #[test]
    fn mock_preview_streams_raw_rgba_frames_and_stops() {
        let preview = mock(HWND(std::ptr::null_mut()));
        preview.start();
        let mut data = PreviewData::default();
        assert!(wait_until(|| {
            preview.sync_into(&mut data);
            data.state == PreviewState::Running && data.has_frame() && data.frames >= 2
        }));
        assert_eq!(data.size, (640, 480));
        assert_eq!(data.pixels.len(), 640 * 480 * 4);
        assert!(data.format_line().contains("MOCK"));
        assert!(data.measured_fps >= 0.0);
        let snapshot = preview.snapshot().expect("snapshot");
        assert_eq!((snapshot.width, snapshot.height), (640, 480));
        let bytes = std::fs::read(&snapshot.path).expect("png file");
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let _ = std::fs::remove_dir_all(PathBuf::from(&snapshot.path).parent().unwrap());
        preview.stop();
        preview.sync_into(&mut data);
        assert_eq!(data.state, PreviewState::Idle);
        assert!(!data.has_frame());
    }

    #[test]
    fn blocked_preview_states_keep_reason_and_restart() {
        let preview = mock(HWND(std::ptr::null_mut()));
        let mut data = PreviewData::default();
        preview.note_asleep("camera is asleep");
        preview.sync_into(&mut data);
        assert_eq!(data.state, PreviewState::Asleep);
        assert!(
            data.message
                .as_deref()
                .unwrap_or_default()
                .contains("asleep")
        );
        preview.note_conflict(vec!["obs64.exe".into(), "chrome.exe".into()]);
        preview.sync_into(&mut data);
        assert_eq!(data.state, PreviewState::Conflict);
        assert_eq!(
            data.conflict_apps,
            vec!["obs64.exe".to_string(), "chrome.exe".to_string()]
        );
        assert!(
            data.message
                .as_deref()
                .unwrap_or_default()
                .contains("obs64.exe")
        );
        preview.clear_blocked();
        preview.sync_into(&mut data);
        assert_eq!(data.state, PreviewState::Idle);
        preview.note_unavailable("camera unavailable");
        preview.sync_into(&mut data);
        assert_eq!(data.state, PreviewState::Unavailable);
        preview.start();
        assert!(wait_until(|| {
            preview.sync_into(&mut data);
            data.state == PreviewState::Running
        }));
        preview.stop();
        preview.sync_into(&mut data);
        assert_eq!(data.state, PreviewState::Idle);
    }
}
