use super::PreviewManager;
use super::frame::{nv12_to_rgba, write_snapshot, yuy2_to_rgba};
use super::metrics::{LatestSlot, measured_fps};
use super::mock::MockPreviewSource;
use super::types::{
    PreviewConfig, PreviewError, PreviewEvent, PreviewFormat, PreviewFrame, PreviewState,
    PreviewStatus, WindowsPreviewSource,
};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone)]
enum Action {
    Frame,
    Empty,
    Error,
    Delay(Duration),
}

#[derive(Clone)]
struct FakeSource {
    actions: Vec<Action>,
    format: Result<PreviewFormat, PreviewError>,
    index: usize,
    width: u32,
    height: u32,
}

impl FakeSource {
    fn new(format: Result<PreviewFormat, PreviewError>, actions: Vec<Action>) -> Self {
        FakeSource {
            actions,
            format,
            index: 0,
            width: 64,
            height: 48,
        }
    }
}

impl WindowsPreviewSource for FakeSource {
    fn open(&mut self) -> Result<PreviewFormat, PreviewError> {
        self.format.clone()
    }

    fn read_frame(&mut self, cancel: &AtomicBool) -> Result<Option<PreviewFrame>, PreviewError> {
        if cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }
        if self.index >= self.actions.len() {
            return Ok(None);
        }
        match self.actions[self.index].clone() {
            Action::Frame => {
                self.index += 1;
                let size = self.width as usize * self.height as usize;
                let mut rgba = vec![0u8; size * 4];
                for pixel in rgba.as_chunks_mut::<4>().0.iter_mut() {
                    pixel[0] = 32;
                    pixel[1] = 64;
                    pixel[2] = 96;
                    pixel[3] = 255;
                }
                Ok(Some(PreviewFrame {
                    width: self.width,
                    height: self.height,
                    rgba,
                }))
            }
            Action::Empty => {
                self.index += 1;
                Ok(None)
            }
            Action::Error => {
                self.index += 1;
                Err(PreviewError::Io("simulated read failure".into()))
            }
            Action::Delay(duration) => {
                thread::sleep(duration);
                self.index += 1;
                Ok(None)
            }
        }
    }

    fn close(&mut self) {}
}

fn factory(
    format: Result<PreviewFormat, PreviewError>,
    actions: Vec<Action>,
) -> super::types::PreviewSourceFactory {
    Arc::new(move || Box::new(FakeSource::new(format.clone(), actions.clone())))
}

fn config() -> PreviewConfig {
    PreviewConfig {
        first_frame_timeout: Duration::from_millis(200),
        stale_after: Duration::from_millis(60),
        ui_interval: Duration::from_millis(1),
        fps_window: Duration::from_secs(2),
        status_interval: Duration::from_millis(5),
        idle_poll: Duration::from_millis(2),
    }
}

fn manager(
    format: Result<PreviewFormat, PreviewError>,
    actions: Vec<Action>,
    config: PreviewConfig,
) -> (PreviewManager, Arc<Mutex<Vec<PreviewEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let manager = PreviewManager::new(
        factory(format, actions),
        Arc::new(move |event| {
            if let Ok(mut events) = sink.lock() {
                events.push(event);
            }
        }),
        config,
    );
    (manager, events)
}

fn wait_until(mut predicate: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if predicate() {
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    predicate()
}

fn format() -> PreviewFormat {
    PreviewFormat {
        width: 640,
        height: 480,
        frame_rate_num: 30,
        frame_rate_den: 1,
        media_type: "YUY2".into(),
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "obsbot-preview-{name}-{}-{}",
        std::process::id(),
        Instant::now().elapsed().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&path);
    path
}

fn status_events(events: &Arc<Mutex<Vec<PreviewEvent>>>) -> Vec<PreviewStatus> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            PreviewEvent::Status(status) => Some((**status).clone()),
            PreviewEvent::Frame(_) => None,
        })
        .collect()
}

#[test]
fn start_emits_a_real_frame_and_stop_returns_to_idle() {
    let (manager, events) = manager(Ok(format()), vec![Action::Frame, Action::Frame], config());
    let first = manager.start();
    assert_eq!(first.state, PreviewState::Starting);
    assert!(wait_until(
        || manager.status().state == PreviewState::Running
    ));
    assert!(wait_until(|| manager.status().frames >= 2));
    let status = manager.status();
    assert_eq!(
        status.format.as_ref().map(|item| item.media_type.as_str()),
        Some("YUY2")
    );
    assert!(status.source_opened);
    assert_eq!(status.first_frame_timeout_ms, 200);
    let frames: Vec<_> = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            PreviewEvent::Frame(frame) => Some(frame.clone()),
            PreviewEvent::Status(_) => None,
        })
        .collect();
    assert!(!frames.is_empty());
    let frame = frames.last().expect("frame");
    assert_eq!((frame.width, frame.height), (64, 48));
    assert_eq!(frame.rgba.len(), 64 * 48 * 4);
    assert!(frame.sequence >= 1);
    assert_eq!(&frame.rgba[..4], &[32, 64, 96, 255]);
    let stopped = manager.stop();
    assert_eq!(stopped.state, PreviewState::Idle);
    assert!(manager.snapshot(&temp_dir("disabled")).is_err());
    let states: Vec<PreviewState> = status_events(&events)
        .into_iter()
        .map(|item| item.state)
        .collect();
    assert!(states.contains(&PreviewState::Starting));
    assert!(states.contains(&PreviewState::Running));
    assert_eq!(manager.status().state, PreviewState::Idle);
}

#[test]
fn first_frame_timeout_moves_to_error_without_claiming_running() {
    let mut cfg = config();
    cfg.first_frame_timeout = Duration::from_millis(40);
    let (manager, events) = manager(Ok(format()), vec![Action::Empty; 100], cfg);
    manager.start();
    assert!(wait_until(|| manager.status().state == PreviewState::Error));
    let status = manager.status();
    assert!(
        status
            .message
            .unwrap_or_default()
            .contains("did not deliver a frame")
    );
    assert!(status.errors >= 1);
    assert!(!status.source_opened);
    let states: Vec<PreviewState> = status_events(&events)
        .into_iter()
        .map(|item| item.state)
        .collect();
    assert!(!states.contains(&PreviewState::Running));
}

#[test]
fn stalled_warning_does_not_require_a_state_change() {
    let mut cfg = config();
    cfg.stale_after = Duration::from_millis(30);
    cfg.status_interval = Duration::from_millis(10);
    let mut actions = vec![Action::Frame];
    actions.extend(vec![Action::Empty; 100]);
    let (manager, events) = manager(Ok(format()), actions, cfg);
    manager.start();
    assert!(wait_until(
        || manager.status().state == PreviewState::Running
    ));
    assert!(wait_until(|| manager.status().stalled));
    let status = manager.status();
    assert_eq!(status.state, PreviewState::Running);
    assert!(status.last_frame_age_ms.is_some_and(|age| age >= 30));
    assert!(wait_until(|| status_events(&events)
        .iter()
        .any(|item| item.stalled)));
    assert_eq!(manager.stop().state, PreviewState::Idle);
}

#[test]
fn an_older_frame_is_dropped_when_ui_rate_is_reached() {
    let mut cfg = config();
    cfg.ui_interval = Duration::from_millis(200);
    cfg.status_interval = Duration::from_millis(10);
    let mut actions = Vec::new();
    for _ in 0..12 {
        actions.push(Action::Delay(Duration::from_millis(2)));
        actions.push(Action::Frame);
    }
    let (manager, _) = manager(Ok(format()), actions, cfg);
    manager.start();
    assert!(wait_until(|| manager.status().frames >= 8));
    let status = manager.status();
    assert!(status.dropped_frames >= 1);
    assert!(status.emitted_frames <= 2);
    assert_eq!(manager.stop().state, PreviewState::Idle);
}

#[test]
fn open_failure_leaves_a_clean_error_or_unavailable_state() {
    let (manager, _) = manager(
        Err(PreviewError::Unavailable("camera gone".into())),
        Vec::new(),
        config(),
    );
    let status = manager.start();
    assert_eq!(status.state, PreviewState::Starting);
    assert!(wait_until(
        || manager.status().state == PreviewState::Unavailable
    ));
    let status = manager.status();
    assert!(!status.device_present);
    assert!(status.message.unwrap_or_default().contains("camera gone"));
}

#[test]
fn read_error_stops_the_stream() {
    let (manager, events) = manager(Ok(format()), vec![Action::Frame, Action::Error], config());
    manager.start();
    assert!(wait_until(|| manager.status().state == PreviewState::Error));
    let status = manager.status();
    assert!(status.errors >= 1);
    assert!(
        status
            .message
            .unwrap_or_default()
            .contains("simulated read failure")
    );
    assert!(
        status_events(&events)
            .iter()
            .any(|item| item.state == PreviewState::Error)
    );
}

#[test]
fn blocked_states_keep_their_reason_and_can_be_restarted() {
    let (manager, _) = manager(Ok(format()), vec![Action::Frame; 5], config());
    let asleep = manager.note_asleep("camera is asleep");
    assert_eq!(asleep.state, PreviewState::Asleep);
    assert!(asleep.message.unwrap_or_default().contains("asleep"));
    let conflict = manager.note_conflict(vec!["chrome.exe".into(), "obs64.exe".into()]);
    assert_eq!(conflict.state, PreviewState::Conflict);
    assert_eq!(
        conflict.conflict_apps,
        vec!["chrome.exe".to_string(), "obs64.exe".to_string()]
    );
    let unavailable = manager.note_unavailable("daemon unavailable");
    assert_eq!(unavailable.state, PreviewState::Unavailable);
    let cleared = manager.clear_blocked();
    assert_eq!(cleared.state, PreviewState::Idle);
    assert!(cleared.message.is_none());
    manager.note_asleep("camera is asleep");
    manager.start();
    assert!(wait_until(
        || manager.status().state == PreviewState::Running
    ));
    assert_eq!(manager.stop().state, PreviewState::Idle);
}

#[test]
fn mock_source_snapshot_writes_a_png_with_negotiated_dimensions() {
    let mut cfg = config();
    cfg.ui_interval = Duration::from_millis(10);
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let manager = PreviewManager::new(
        Arc::new(|| Box::new(MockPreviewSource::new()) as Box<dyn WindowsPreviewSource>),
        Arc::new(move |event| {
            if let Ok(mut events) = sink.lock() {
                events.push(event);
            }
        }),
        cfg,
    );
    manager.start();
    assert!(wait_until(
        || manager.status().state == PreviewState::Running
    ));
    let directory = temp_dir("mock");
    let snapshot = manager.snapshot(&directory).expect("snapshot");
    assert_eq!(snapshot.width, 640);
    assert_eq!(snapshot.height, 480);
    let bytes = std::fs::read(&snapshot.path).expect("snapshot file");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let reader = decoder.read_info().expect("png header");
    let info = reader.info();
    assert_eq!((info.width, info.height), (640, 480));
    assert_eq!(manager.stop().state, PreviewState::Idle);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn snapshot_filenames_never_collide() {
    let directory = temp_dir("collision");
    let frame = PreviewFrame {
        width: 2,
        height: 2,
        rgba: vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ],
    };
    let first = write_snapshot(&directory, &frame, 1700000000000).expect("first");
    let second = write_snapshot(&directory, &frame, 1700000000000).expect("second");
    let third = write_snapshot(&directory, &frame, 1700000000000).expect("third");
    assert_ne!(first.path, second.path);
    assert_ne!(second.path, third.path);
    assert!(first.path.ends_with("snapshot-1700000000000.png"));
    assert!(second.path.ends_with("snapshot-1700000000000-1.png"));
    assert!(third.path.ends_with("snapshot-1700000000000-2.png"));
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn snapshot_rejects_a_frame_with_wrong_buffer_size() {
    let frame = PreviewFrame {
        width: 4,
        height: 4,
        rgba: vec![0; 10],
    };
    assert!(super::frame::encode_png(&frame).is_err());
}

#[test]
fn latest_slot_replaces_stale_values_and_counts_drops() {
    let mut slot = LatestSlot::new();
    assert!(!slot.replace(1));
    assert_eq!(slot.dropped(), 0);
    assert!(slot.replace(2));
    assert_eq!(slot.dropped(), 1);
    assert_eq!(slot.peek(), Some(&2));
    assert_eq!(slot.take(), Some(2));
    assert_eq!(slot.take(), None);
}

#[test]
fn measured_fps_uses_only_the_rolling_window() {
    let base = Instant::now();
    let mut times = VecDeque::new();
    for index in 0..30 {
        times.push_back(base + Duration::from_millis(index * 33));
    }
    let now = base + Duration::from_millis(29 * 33);
    let fps = measured_fps(&times, now, Duration::from_millis(500));
    assert!(fps > 25.0 && fps < 35.0, "fps was {fps}");
    let later = now + Duration::from_secs(3);
    assert_eq!(measured_fps(&times, later, Duration::from_millis(500)), 0.0);
}

#[test]
fn yuy2_and_nv12_convert_black_and_white_pixels() {
    let black = [16u8, 128, 16, 128, 16, 128, 16, 128];
    let rgba = yuy2_to_rgba(&black, 2, 2).expect("yuy2");
    assert_eq!(rgba.len(), 16);
    assert!(rgba.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
    assert!(
        rgba.as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[0] < 8 && pixel[1] < 8 && pixel[2] < 8)
    );
    let nv12_black = [16u8, 16, 16, 16, 128, 128];
    let rgba = nv12_to_rgba(&nv12_black, 2, 2).expect("nv12");
    assert_eq!(rgba.len(), 16);
    assert!(
        rgba.as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[0] < 8 && pixel[1] < 8 && pixel[2] < 8)
    );
    let rgba = nv12_to_rgba(&[235u8, 235, 235, 235, 128, 128], 2, 2).expect("white nv12");
    assert!(
        rgba.as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[0] >= 250 && pixel[1] >= 250 && pixel[2] >= 250)
    );
    assert!(yuy2_to_rgba(&[0u8; 6], 1, 2).is_err() && nv12_to_rgba(&[0u8; 4], 2, 2).is_err());
}
