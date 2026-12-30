use crate::preview::metrics::measured_fps;
use crate::preview::types::{
    PreviewConfig, PreviewError, PreviewEvent, PreviewEventSink, PreviewFormat, PreviewFrame,
    PreviewFrameEvent, PreviewSnapshot, PreviewSourceFactory, PreviewState, PreviewStatus,
};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Worker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

struct Inner {
    state: PreviewState,
    message: Option<String>,
    format: Option<PreviewFormat>,
    formats: Vec<PreviewFormat>,
    default_format_key: String,
    requested_format_key: String,
    source_opened: bool,
    device_present: bool,
    frames: u64,
    emitted_frames: u64,
    dropped_frames: u64,
    errors: u64,
    first_frame_ms: Option<u64>,
    conflict_apps: Vec<String>,
    last_frame_at: Option<Instant>,
    frame_times: VecDeque<Instant>,
    latest_frame: Option<PreviewFrame>,
    worker: Option<Worker>,
}

impl Inner {
    fn new() -> Self {
        Inner {
            state: PreviewState::Idle,
            message: None,
            format: None,
            formats: Vec::new(),
            default_format_key: String::new(),
            requested_format_key: String::new(),
            source_opened: false,
            device_present: false,
            frames: 0,
            emitted_frames: 0,
            dropped_frames: 0,
            errors: 0,
            first_frame_ms: None,
            conflict_apps: Vec::new(),
            last_frame_at: None,
            frame_times: VecDeque::new(),
            latest_frame: None,
            worker: None,
        }
    }

    fn reset_idle(&mut self) {
        self.state = PreviewState::Idle;
        self.message = None;
        self.format = None;
        self.source_opened = false;
        self.device_present = false;
        self.frames = 0;
        self.emitted_frames = 0;
        self.dropped_frames = 0;
        self.errors = 0;
        self.first_frame_ms = None;
        self.conflict_apps.clear();
        self.last_frame_at = None;
        self.frame_times.clear();
        self.latest_frame = None;
    }

    fn reset_starting(&mut self) {
        self.reset_idle();
        self.state = PreviewState::Starting;
        self.message = Some("opening the camera stream".into());
    }

    fn status(&self, now: Instant, config: &PreviewConfig) -> PreviewStatus {
        let last_frame_age_ms = self
            .last_frame_at
            .and_then(|at| now.checked_duration_since(at))
            .map(|elapsed| elapsed.as_millis() as u64);
        let stalled = self.state == PreviewState::Running
            && last_frame_age_ms.is_some_and(|age| age >= config.stale_after.as_millis() as u64);
        PreviewStatus {
            state: self.state,
            message: self.message.clone(),
            format: self.format.clone(),
            formats: self.formats.clone(),
            default_format_key: self.default_format_key.clone(),
            requested_format_key: self.requested_format_key.clone(),
            source_opened: self.source_opened,
            device_present: self.device_present,
            frames: self.frames,
            emitted_frames: self.emitted_frames,
            dropped_frames: self.dropped_frames,
            errors: self.errors,
            measured_fps: measured_fps(&self.frame_times, now, config.fps_window),
            last_frame_age_ms,
            stalled,
            first_frame_ms: self.first_frame_ms,
            first_frame_timeout_ms: config.first_frame_timeout.as_millis() as u64,
            conflict_apps: self.conflict_apps.clone(),
        }
    }
}

struct Shared {
    config: PreviewConfig,
    inner: Mutex<Inner>,
    requested_format: Mutex<String>,
}

pub struct PreviewManager {
    shared: Arc<Shared>,
    factory: PreviewSourceFactory,
    emit: PreviewEventSink,
}

impl PreviewManager {
    pub fn new(
        factory: PreviewSourceFactory,
        emit: PreviewEventSink,
        config: PreviewConfig,
    ) -> Self {
        PreviewManager {
            shared: Arc::new(Shared {
                config,
                inner: Mutex::new(Inner::new()),
                requested_format: Mutex::new(String::new()),
            }),
            factory,
            emit,
        }
    }

    pub fn status(&self) -> PreviewStatus {
        let inner = lock(&self.shared.inner);
        inner.status(Instant::now(), &self.shared.config)
    }

    pub fn select_format(&self, key: &str) -> PreviewStatus {
        let key = key.to_string();
        *lock(&self.shared.requested_format) = key.clone();
        let active = {
            let mut inner = lock(&self.shared.inner);
            inner.requested_format_key = key;
            inner.worker.is_some()
                || matches!(
                    inner.state,
                    PreviewState::Starting | PreviewState::Running | PreviewState::Stopping
                )
        };
        if active {
            self.stop();
            return self.start();
        }
        let status = {
            let mut inner = lock(&self.shared.inner);
            inner.message = Some("preview format selected".into());
            inner.status(Instant::now(), &self.shared.config)
        };
        self.emit(PreviewEvent::Status(Box::new(status.clone())));
        status
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self.status().state,
            PreviewState::Starting | PreviewState::Running | PreviewState::Stopping
        )
    }

    pub fn start(&self) -> PreviewStatus {
        self.reap_finished();
        let status = {
            let mut inner = lock(&self.shared.inner);
            if inner.worker.is_some() {
                return inner.status(Instant::now(), &self.shared.config);
            }
            inner.reset_starting();
            let stop = Arc::new(AtomicBool::new(false));
            let shared = Arc::clone(&self.shared);
            let factory = Arc::clone(&self.factory);
            let emit = Arc::clone(&self.emit);
            let thread_stop = Arc::clone(&stop);
            let handle = thread::Builder::new()
                .name("obsbot-preview".into())
                .spawn(move || worker(shared, factory, emit, thread_stop));
            match handle {
                Ok(handle) => {
                    inner.worker = Some(Worker {
                        stop,
                        handle: Some(handle),
                    });
                    inner.status(Instant::now(), &self.shared.config)
                }
                Err(error) => {
                    inner.state = PreviewState::Error;
                    inner.message = Some(format!("cannot start the preview worker: {error}"));
                    inner.errors = inner.errors.saturating_add(1);
                    inner.status(Instant::now(), &self.shared.config)
                }
            }
        };
        self.emit(PreviewEvent::Status(Box::new(status.clone())));
        status
    }

    pub fn stop(&self) -> PreviewStatus {
        let (worker, stopping) = {
            let mut inner = lock(&self.shared.inner);
            match inner.worker.take() {
                Some(worker) => {
                    worker.stop.store(true, Ordering::SeqCst);
                    let active = matches!(
                        inner.state,
                        PreviewState::Starting | PreviewState::Running | PreviewState::Stopping
                    );
                    if active {
                        inner.state = PreviewState::Stopping;
                        inner.message = Some("stopping preview".into());
                    }
                    let status = inner.status(Instant::now(), &self.shared.config);
                    (Some(worker), active.then_some(status))
                }
                None => {
                    let active = matches!(
                        inner.state,
                        PreviewState::Starting | PreviewState::Running | PreviewState::Stopping
                    );
                    if active {
                        inner.reset_idle();
                        let status = inner.status(Instant::now(), &self.shared.config);
                        (None, Some(status))
                    } else {
                        (None, None)
                    }
                }
            }
        };
        if let Some(status) = stopping {
            self.emit(PreviewEvent::Status(Box::new(status)));
        }
        if let Some(mut worker) = worker
            && let Some(handle) = worker.handle.take()
        {
            let _ = handle.join();
        }
        let final_status = {
            let mut inner = lock(&self.shared.inner);
            let active = matches!(
                inner.state,
                PreviewState::Starting | PreviewState::Running | PreviewState::Stopping
            );
            if active {
                inner.reset_idle();
            }
            inner.status(Instant::now(), &self.shared.config)
        };
        self.emit(PreviewEvent::Status(Box::new(final_status.clone())));
        final_status
    }

    pub fn clear_blocked(&self) -> PreviewStatus {
        let status = {
            let mut inner = lock(&self.shared.inner);
            if inner.worker.is_none()
                && matches!(
                    inner.state,
                    PreviewState::Asleep
                        | PreviewState::Conflict
                        | PreviewState::Unavailable
                        | PreviewState::Error
                )
            {
                inner.reset_idle();
            }
            inner.status(Instant::now(), &self.shared.config)
        };
        self.emit(PreviewEvent::Status(Box::new(status.clone())));
        status
    }

    pub fn note_asleep(&self, message: impl Into<String>) -> PreviewStatus {
        self.note_blocked(PreviewState::Asleep, message.into(), Vec::new())
    }

    pub fn note_conflict(&self, apps: Vec<String>) -> PreviewStatus {
        let message = format!(
            "another application is using the camera: {}",
            apps.join(", ")
        );
        self.note_blocked(PreviewState::Conflict, message, apps)
    }

    pub fn note_unavailable(&self, message: impl Into<String>) -> PreviewStatus {
        self.note_blocked(PreviewState::Unavailable, message.into(), Vec::new())
    }

    fn note_blocked(
        &self,
        state: PreviewState,
        message: String,
        apps: Vec<String>,
    ) -> PreviewStatus {
        let status = {
            let mut inner = lock(&self.shared.inner);
            if inner.worker.is_some() {
                return inner.status(Instant::now(), &self.shared.config);
            }
            inner.reset_idle();
            inner.state = state;
            inner.message = Some(message);
            inner.conflict_apps = apps;
            inner.status(Instant::now(), &self.shared.config)
        };
        self.emit(PreviewEvent::Status(Box::new(status.clone())));
        status
    }

    pub fn snapshot(&self, directory: &Path) -> Result<PreviewSnapshot, PreviewError> {
        let frame = {
            let inner = lock(&self.shared.inner);
            if inner.state != PreviewState::Running {
                return Err(PreviewError::Unavailable(
                    "preview is not running; start the preview first".into(),
                ));
            }
            match &inner.latest_frame {
                Some(frame) => frame.clone(),
                None => {
                    return Err(PreviewError::Unavailable(
                        "no decoded frame is available yet".into(),
                    ));
                }
            }
        };
        let epoch_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or(0);
        crate::preview::frame::write_snapshot(directory, &frame, epoch_ms)
    }

    fn reap_finished(&self) {
        let finished = {
            let mut inner = lock(&self.shared.inner);
            let done = inner
                .worker
                .as_ref()
                .and_then(|worker| worker.handle.as_ref())
                .is_some_and(JoinHandle::is_finished);
            if done { inner.worker.take() } else { None }
        };
        if let Some(mut worker) = finished
            && let Some(handle) = worker.handle.take()
        {
            let _ = handle.join();
        }
    }

    fn emit(&self, event: PreviewEvent) {
        (self.emit)(event);
    }
}

impl Drop for PreviewManager {
    fn drop(&mut self) {
        let worker = {
            let mut inner = lock(&self.shared.inner);
            inner.worker.take()
        };
        if let Some(mut worker) = worker {
            worker.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = worker.handle.take() {
                let _ = handle.join();
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn worker(
    shared: Arc<Shared>,
    factory: PreviewSourceFactory,
    emit: PreviewEventSink,
    stop: Arc<AtomicBool>,
) {
    let config = shared.config.clone();
    let requested_format = lock(&shared.requested_format).clone();
    let started = Instant::now();
    let mut source = factory();
    source.set_requested_format(&requested_format);
    let format = match source.open() {
        Ok(format) => format,
        Err(error) => {
            let status = {
                let mut inner = lock(&shared.inner);
                apply_open_error(&mut inner, error);
                inner.status(Instant::now(), &config)
            };
            emit(PreviewEvent::Status(Box::new(status)));
            source.close();
            return;
        }
    };
    {
        let status = {
            let mut inner = lock(&shared.inner);
            inner.format = Some(format.clone());
            inner.formats = source.available_formats();
            inner.default_format_key = source.default_format_key();
            inner.requested_format_key = requested_format;
            inner.source_opened = true;
            inner.device_present = true;
            inner.message = Some(format!(
                "waiting for the first frame at {}x{}@{:.0}",
                format.width,
                format.height,
                format.fps()
            ));
            inner.status(Instant::now(), &config)
        };
        emit(PreviewEvent::Status(Box::new(status)));
    }
    let mut next_ui_emit = Instant::now();
    let mut last_status_emit = Instant::now();
    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let now = Instant::now();
        let first_frame_pending = {
            let inner = lock(&shared.inner);
            inner.state == PreviewState::Starting && inner.first_frame_ms.is_none()
        };
        if first_frame_pending
            && now
                .checked_duration_since(started)
                .is_some_and(|elapsed| elapsed >= config.first_frame_timeout)
        {
            let status = {
                let mut inner = lock(&shared.inner);
                inner.state = PreviewState::Error;
                inner.errors = inner.errors.saturating_add(1);
                inner.source_opened = false;
                inner.message = Some(format!(
                    "the camera did not deliver a frame within {} ms",
                    config.first_frame_timeout.as_millis()
                ));
                inner.status(Instant::now(), &config)
            };
            emit(PreviewEvent::Status(Box::new(status)));
            break;
        }
        match source.read_frame(&stop) {
            Ok(Some(frame)) => {
                let now = Instant::now();
                let mut frame_event = None;
                let mut status_to_emit = None;
                {
                    let mut inner = lock(&shared.inner);
                    inner.frames = inner.frames.saturating_add(1);
                    inner.last_frame_at = Some(now);
                    inner.frame_times.push_back(now);
                    while inner.frame_times.front().is_some_and(|oldest| {
                        now.checked_duration_since(*oldest)
                            .is_some_and(|age| age > config.fps_window)
                    }) {
                        inner.frame_times.pop_front();
                    }
                    inner.latest_frame = Some(frame.clone());
                    let first_frame = inner.state == PreviewState::Starting;
                    if first_frame {
                        inner.state = PreviewState::Running;
                        inner.first_frame_ms = Some(started.elapsed().as_millis() as u64);
                        inner.message = None;
                    }
                    let emit_now = first_frame || now >= next_ui_emit;
                    if emit_now {
                        inner.emitted_frames = inner.emitted_frames.saturating_add(1);
                        frame_event = Some(PreviewFrameEvent {
                            rgba: Vec::new(),
                            width: frame.width,
                            height: frame.height,
                            sequence: inner.emitted_frames,
                        });
                        next_ui_emit = now + config.ui_interval;
                    } else {
                        inner.dropped_frames = inner.dropped_frames.saturating_add(1);
                    }
                    if first_frame
                        || now
                            .checked_duration_since(last_status_emit)
                            .is_some_and(|elapsed| elapsed >= config.status_interval)
                    {
                        last_status_emit = now;
                        status_to_emit = Some(inner.status(now, &config));
                    }
                }
                if let Some(mut event) = frame_event {
                    event.rgba = frame.rgba;
                    emit(PreviewEvent::Frame(event));
                }
                if let Some(status) = status_to_emit {
                    emit(PreviewEvent::Status(Box::new(status)));
                }
            }
            Ok(None) => {
                let now = Instant::now();
                let status = {
                    let inner = lock(&shared.inner);
                    let due = now
                        .checked_duration_since(last_status_emit)
                        .is_some_and(|elapsed| elapsed >= config.status_interval);
                    if due {
                        last_status_emit = now;
                        Some(inner.status(now, &config))
                    } else {
                        None
                    }
                };
                if let Some(status) = status {
                    emit(PreviewEvent::Status(Box::new(status)));
                }
                thread::sleep(config.idle_poll);
            }
            Err(error) => {
                let status = {
                    let mut inner = lock(&shared.inner);
                    apply_read_error(&mut inner, error);
                    inner.status(Instant::now(), &config)
                };
                emit(PreviewEvent::Status(Box::new(status)));
                break;
            }
        }
    }
    source.close();
    let status = {
        let mut inner = lock(&shared.inner);
        if stop.load(Ordering::SeqCst) {
            inner.reset_idle();
        } else {
            inner.source_opened = false;
            inner.latest_frame = None;
            if inner.state == PreviewState::Unavailable {
                inner.device_present = false;
            }
            if matches!(inner.state, PreviewState::Starting | PreviewState::Running) {
                inner.state = PreviewState::Idle;
                inner.message = None;
            }
        }
        inner.worker = None;
        inner.status(Instant::now(), &config)
    };
    emit(PreviewEvent::Status(Box::new(status)));
}

fn apply_open_error(inner: &mut Inner, error: PreviewError) {
    inner.source_opened = false;
    inner.format = None;
    inner.latest_frame = None;
    let message = error.message();
    match error {
        PreviewError::Asleep(_) => {
            inner.state = PreviewState::Asleep;
            inner.device_present = true;
            inner.message = Some(message);
        }
        PreviewError::Conflict(apps) => {
            inner.state = PreviewState::Conflict;
            inner.device_present = true;
            inner.message = Some(message);
            inner.conflict_apps = apps;
        }
        PreviewError::Unavailable(_) => {
            inner.state = PreviewState::Unavailable;
            inner.device_present = false;
            inner.errors = inner.errors.saturating_add(1);
            inner.message = Some(message);
        }
        _ => {
            inner.state = PreviewState::Error;
            inner.device_present = true;
            inner.errors = inner.errors.saturating_add(1);
            inner.message = Some(message);
        }
    }
}

fn apply_read_error(inner: &mut Inner, error: PreviewError) {
    inner.source_opened = false;
    inner.latest_frame = None;
    let message = error.message();
    match error {
        PreviewError::Asleep(_) => {
            inner.state = PreviewState::Asleep;
            inner.message = Some(message);
        }
        PreviewError::Conflict(apps) => {
            inner.state = PreviewState::Conflict;
            inner.message = Some(message);
            inner.conflict_apps = apps;
        }
        PreviewError::Unavailable(_) => {
            inner.state = PreviewState::Unavailable;
            inner.device_present = false;
            inner.errors = inner.errors.saturating_add(1);
            inner.message = Some(message);
        }
        _ => {
            inner.state = PreviewState::Error;
            inner.errors = inner.errors.saturating_add(1);
            inner.message = Some(message);
        }
    }
}
