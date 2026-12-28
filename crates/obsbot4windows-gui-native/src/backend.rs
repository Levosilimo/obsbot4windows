use obsbot_proto::{Device, State as ProtoState};
use obsbot4windows_gui_bridge::{BridgeEvent, DesktopBridge};
use obsbot4windows_gui_core::model::UiCommand;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const BACKEND_MESSAGE: u32 = WM_APP + 2;

#[derive(Debug, Clone)]
pub enum BackendEvent {
    Bridge(BridgeEvent),
    CommandFinished {
        command: UiCommand,
        result: Result<(), String>,
    },
}

pub struct BackendHandle {
    sender: Option<mpsc::Sender<UiCommand>>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl BackendHandle {
    pub fn send(&self, command: UiCommand) -> Result<(), String> {
        let Some(sender) = &self.sender else {
            return Err("backend is shutting down".into());
        };
        sender
            .send(command)
            .map_err(|_| "backend thread is not running".to_string())
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.sender.take();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

pub fn spawn(
    hwnd: HWND,
    endpoint: PathBuf,
    fake: Option<Vec<String>>,
) -> (BackendHandle, Arc<Mutex<Vec<BackendEvent>>>) {
    let shared = Arc::new(Mutex::new(Vec::new()));
    let (sender, receiver) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let raw = hwnd.0 as isize;
    let thread_shared = Arc::clone(&shared);
    let thread_stop = Arc::clone(&stop);
    let join = match thread::Builder::new()
        .name("obsbot-native-backend".into())
        .spawn(move || {
            backend_thread(raw, endpoint, fake, receiver, thread_stop, thread_shared);
        }) {
        Ok(join) => join,
        Err(error) => {
            stop.store(true, Ordering::SeqCst);
            push(
                &shared,
                raw,
                BackendEvent::Bridge(BridgeEvent::Disconnected {
                    message: format!("backend thread failed to start: {error}"),
                }),
            );
            return (
                BackendHandle {
                    sender: None,
                    stop,
                    join: None,
                },
                shared,
            );
        }
    };
    (
        BackendHandle {
            sender: Some(sender),
            stop,
            join: Some(join),
        },
        shared,
    )
}

fn push(shared: &Arc<Mutex<Vec<BackendEvent>>>, hwnd: isize, event: BackendEvent) {
    crate::sync::lock(shared).push(event);
    unsafe {
        let _ = PostMessageW(
            Some(HWND(hwnd as *mut c_void)),
            BACKEND_MESSAGE,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

fn pick_device(devices: &[Device]) -> Option<String> {
    devices
        .iter()
        .find(|device| device.available && device.model != "unknown")
        .or_else(|| devices.iter().find(|device| device.model != "unknown"))
        .or_else(|| devices.first())
        .map(|device| device.id.clone())
}

fn backend_thread(
    hwnd: isize,
    endpoint: PathBuf,
    fake: Option<Vec<String>>,
    receiver: mpsc::Receiver<UiCommand>,
    stop: Arc<AtomicBool>,
    shared: Arc<Mutex<Vec<BackendEvent>>>,
) {
    let bridge = match DesktopBridge::new(endpoint.clone(), fake) {
        Ok(bridge) => bridge,
        Err(error) => {
            push(
                &shared,
                hwnd,
                BackendEvent::Bridge(BridgeEvent::Disconnected {
                    message: error.to_string(),
                }),
            );
            return;
        }
    };
    let hello = match bridge.hello() {
        Ok(hello) => hello,
        Err(error) => {
            push(
                &shared,
                hwnd,
                BackendEvent::Bridge(BridgeEvent::Disconnected {
                    message: error.to_string(),
                }),
            );
            return;
        }
    };
    let selected = pick_device(&hello.devices);
    push(
        &shared,
        hwnd,
        BackendEvent::Bridge(BridgeEvent::Connected {
            hello: hello.clone(),
        }),
    );
    if let Some(device_id) = &selected {
        if let Some(rev_state) = hello.states.get(device_id) {
            push(
                &shared,
                hwnd,
                BackendEvent::Bridge(BridgeEvent::State {
                    device: device_id.clone(),
                    rev: rev_state.rev,
                    state: rev_state.state.clone(),
                }),
            );
        } else if let Ok(reply) = bridge.get(device_id, None) {
            push(
                &shared,
                hwnd,
                BackendEvent::Bridge(BridgeEvent::State {
                    device: device_id.clone(),
                    rev: reply.rev,
                    state: reply.state,
                }),
            );
        }
    }
    let watch_shared = Arc::clone(&shared);
    let watch_stop = Arc::clone(&stop);
    let watch = match thread::Builder::new()
        .name("obsbot-native-watch".into())
        .spawn(move || {
            obsbot4windows_gui_bridge::watch_endpoint(endpoint, watch_stop, move |event| {
                push(&watch_shared, hwnd, BackendEvent::Bridge(event));
            });
        }) {
        Ok(watch) => Some(watch),
        Err(error) => {
            push(
                &shared,
                hwnd,
                BackendEvent::Bridge(BridgeEvent::Disconnected {
                    message: format!("live watch thread failed to start: {error}"),
                }),
            );
            None
        }
    };
    loop {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(command) => {
                let Some(device_id) = selected.clone() else {
                    push(
                        &shared,
                        hwnd,
                        BackendEvent::CommandFinished {
                            command,
                            result: Err("no camera selected".into()),
                        },
                    );
                    continue;
                };
                match run_command(&bridge, &device_id, &command) {
                    Ok(state) => {
                        if let Some((rev, state)) = &state {
                            push(
                                &shared,
                                hwnd,
                                BackendEvent::Bridge(BridgeEvent::State {
                                    device: device_id.clone(),
                                    rev: *rev,
                                    state: state.clone(),
                                }),
                            );
                        }
                        push(
                            &shared,
                            hwnd,
                            BackendEvent::CommandFinished {
                                command,
                                result: Ok(()),
                            },
                        );
                    }
                    Err(message) => {
                        push(
                            &shared,
                            hwnd,
                            BackendEvent::CommandFinished {
                                command,
                                result: Err(message),
                            },
                        );
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    stop.store(true, Ordering::SeqCst);
    if let Some(watch) = watch {
        let _ = watch.join();
    }
    drop(bridge);
}

fn run_command(
    bridge: &DesktopBridge,
    device: &str,
    command: &UiCommand,
) -> Result<Option<(u64, ProtoState)>, String> {
    match command {
        UiCommand::Set { path, value } => {
            let reply = bridge
                .set(device, path, value.clone())
                .map_err(|error| error.to_string())?;
            Ok(reply.state.map(|state| (reply.rev, state)))
        }
        UiCommand::Act { action, params } => {
            let reply = bridge
                .act(device, action, params.clone())
                .map_err(|error| error.to_string())?;
            Ok(reply.state.map(|state| (reply.rev, state)))
        }
        UiCommand::GetState => {
            let reply = bridge
                .get(device, None)
                .map_err(|error| error.to_string())?;
            Ok(Some((reply.rev, reply.state)))
        }
    }
}
