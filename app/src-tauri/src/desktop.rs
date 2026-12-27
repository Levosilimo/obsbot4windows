use crate::bridge::{
    BridgeError, CommandReply, DesktopBridge, StateReply, parse_fake_args, watch_endpoint,
};
use obsbot_proto::HelloOk;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager, RunEvent, State};

struct DesktopState {
    bridge: Result<Arc<DesktopBridge>, BridgeError>,
}

impl DesktopState {
    fn bridge(&self) -> Result<Arc<DesktopBridge>, BridgeError> {
        self.bridge.clone()
    }
}

#[tauri::command]
fn bridge_hello(state: State<'_, DesktopState>) -> Result<HelloOk, BridgeError> {
    state.bridge()?.hello()
}

#[tauri::command]
fn bridge_get(
    state: State<'_, DesktopState>,
    device: String,
    paths: Option<Vec<String>>,
) -> Result<StateReply, BridgeError> {
    state.bridge()?.get(&device, paths)
}

#[tauri::command]
fn bridge_set(
    state: State<'_, DesktopState>,
    device: String,
    path: String,
    value: Value,
) -> Result<CommandReply, BridgeError> {
    state.bridge()?.set(&device, &path, value)
}

#[tauri::command]
fn bridge_do(
    state: State<'_, DesktopState>,
    device: String,
    action: String,
    params: Value,
) -> Result<CommandReply, BridgeError> {
    state.bridge()?.act(&device, &action, params)
}

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let endpoint = obsbot_proto::ipc::endpoint_path().unwrap_or_default();
    let bridge = match parse_fake_args(&args) {
        Ok(fake) => DesktopBridge::new(endpoint, fake).map(Arc::new),
        Err(message) => Err(BridgeError::new("invalid", message)),
    };
    let watch_bridge = bridge.clone();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(move |app| {
            let stop = Arc::new(AtomicBool::new(false));
            app.manage(stop.clone());
            app.manage(DesktopState { bridge });
            if let Ok(bridge) = watch_bridge {
                let endpoint = bridge.endpoint().to_path_buf();
                let handle = app.handle().clone();
                std::thread::Builder::new()
                    .name("obsbot-bridge-watch".into())
                    .spawn(move || {
                        watch_endpoint(endpoint, stop, move |event| {
                            let _ = handle.emit("bridge-event", event);
                        });
                    })
                    .map_err(|error| Box::new(error) as Box<dyn std::error::Error>)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bridge_hello,
            bridge_get,
            bridge_set,
            bridge_do
        ])
        .build(tauri::generate_context!())
        .expect("cannot build OBSBot4Windows");
    app.run(|app_handle, event| {
        if matches!(event, RunEvent::Exit)
            && let Some(stop) = app_handle.try_state::<Arc<AtomicBool>>()
        {
            stop.store(true, Ordering::SeqCst);
        }
    });
}
