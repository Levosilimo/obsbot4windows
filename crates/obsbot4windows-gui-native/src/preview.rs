use obsbot_windows::preview::{MfPreviewSource, WindowsPreviewSource};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

#[derive(Default)]
pub struct PreviewShared {
    pub format: Option<String>,
    pub error: Option<String>,
    pub seq: u64,
    pub size: (u32, u32),
    pub pixels: Vec<u8>,
}

pub struct PreviewHandle {
    pub cancel: Arc<AtomicBool>,
    pub join: Option<thread::JoinHandle<()>>,
}

impl PreviewHandle {
    pub fn stop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

pub fn spawn_preview(hwnd: HWND, shared: Arc<Mutex<PreviewShared>>) -> PreviewHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let thread_cancel = Arc::clone(&cancel);
    let raw = hwnd.0 as isize;
    let join = thread::spawn(move || {
        let post = || unsafe {
            let _ = PostMessageW(
                Some(HWND(raw as *mut c_void)),
                WM_APP + 1,
                WPARAM(0),
                LPARAM(0),
            );
        };
        let mut source = MfPreviewSource::new();
        match source.open() {
            Ok(format) => {
                shared.lock().unwrap().format = Some(format!(
                    "{}×{} · {:.0} fps · {}",
                    format.width,
                    format.height,
                    format.fps(),
                    format.media_type
                ));
                post();
                while !thread_cancel.load(Ordering::SeqCst) {
                    match source.read_frame(&thread_cancel) {
                        Ok(Some(frame)) => {
                            let mut state = shared.lock().unwrap();
                            state.seq = state.seq.wrapping_add(1);
                            state.size = (frame.width, frame.height);
                            state.pixels = frame.rgba;
                            drop(state);
                            post();
                        }
                        Ok(None) => {
                            if thread_cancel.load(Ordering::SeqCst) {
                                break;
                            }
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => {
                            let mut state = shared.lock().unwrap();
                            state.error = Some(error.message());
                            drop(state);
                            post();
                            break;
                        }
                    }
                }
            }
            Err(error) => {
                let mut state = shared.lock().unwrap();
                state.error = Some(error.message());
                drop(state);
                post();
            }
        }
        source.close();
    });
    PreviewHandle {
        cancel,
        join: Some(join),
    }
}
