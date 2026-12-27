use crate::bridge::{
    BridgeError, BridgeEvent, CommandReply, DesktopBridge, StateReply, parse_fake_args,
    watch_endpoint,
};
use crate::diagnostics;
use crate::preview::{PreviewController, PreviewSnapshotReply, PreviewStatusReply};
use crate::tray_model::{TrayModel, TrayView};
use crate::updater::{self, UpdateInfo};
use crate::window_fit::fit_to_work_area;
use obsbot_proto::{Device, HelloOk, State};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, RunEvent, State as TauriState, WindowEvent};
use tauri_plugin_autostart::AutoLaunchManager;
use tauri_plugin_window_state::StateFlags;

const MAIN_WINDOW: &str = "main";
const TRAY_ID: &str = "obsbot4windows-tray";
const CLOSE_NOTICE: &str =
    "OBSBot4Windows is still running in the system tray. Use Quit in the tray menu to exit.";

struct DesktopRuntime {
    stop: Arc<AtomicBool>,
    quitting: AtomicBool,
    close_hint_shown: AtomicBool,
}

impl DesktopRuntime {
    fn new() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            quitting: AtomicBool::new(false),
            close_hint_shown: AtomicBool::new(false),
        }
    }
}

struct DesktopState {
    bridge: Result<Arc<DesktopBridge>, BridgeError>,
    log: PathBuf,
}

impl DesktopState {
    fn bridge(&self) -> Result<Arc<DesktopBridge>, BridgeError> {
        self.bridge.clone()
    }
}

struct TrayController {
    tray: TrayIcon,
    model: Mutex<TrayModel>,
}

impl TrayController {
    fn refresh(&self) {
        let handle = self.tray.app_handle().clone();
        let view = self.view();
        let autostart = autostart_enabled(&handle);
        match build_menu(&handle, &view, autostart) {
            Ok(menu) => {
                let _ = self.tray.set_menu(Some(menu));
                let _ = self.tray.set_tooltip(Some(view.tooltip.as_str()));
            }
            Err(error) => app_log(&handle, &format!("tray menu build failed: {error}")),
        }
    }

    fn view(&self) -> TrayView {
        match self.model.lock() {
            Ok(model) => model.view(),
            Err(poisoned) => poisoned.into_inner().view(),
        }
    }
}

fn app_log(app: &AppHandle, message: &str) {
    if let Some(state) = app.try_state::<DesktopState>() {
        diagnostics::append_log(&state.log, message);
    }
}

fn log_to(path: &Path, message: &str) {
    diagnostics::append_log(path, message);
}

fn autostart_enabled(app: &AppHandle) -> bool {
    app.try_state::<AutoLaunchManager>()
        .map(|manager| manager.is_enabled().unwrap_or(false))
        .unwrap_or(false)
}

fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<bool, BridgeError> {
    let manager = app
        .try_state::<AutoLaunchManager>()
        .ok_or_else(|| BridgeError::new("autostart", "the autostart manager is unavailable"))?;
    let outcome = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    match outcome {
        Ok(()) => {
            let actual = manager.is_enabled().unwrap_or(enabled);
            app_log(app, &format!("autostart set to {actual}"));
            Ok(actual)
        }
        Err(error) => {
            app_log(app, &format!("autostart change failed: {error}"));
            Err(BridgeError::new("autostart", error.to_string()))
        }
    }
}

fn build_menu(
    app: &AppHandle,
    view: &TrayView,
    autostart: bool,
) -> tauri::Result<Menu<tauri::Wry>> {
    let show = MenuItemBuilder::with_id("show", "Show OBSBot4Windows").build(app)?;
    let status = MenuItemBuilder::with_id("status", &view.status_text)
        .enabled(false)
        .build(app)?;
    let wake_sleep = MenuItemBuilder::with_id("wake-sleep", view.wake_label)
        .enabled(view.action_enabled)
        .build(app)?;
    let mut tracking = SubmenuBuilder::with_id(app, "tracking-menu", "Tracking mode")
        .enabled(!view.tracking_modes.is_empty());
    if view.tracking_modes.is_empty() {
        let empty = MenuItemBuilder::new("No tracking modes available")
            .enabled(false)
            .build(app)?;
        tracking = tracking.item(&empty);
    } else {
        for mode in &view.tracking_modes {
            let item =
                CheckMenuItemBuilder::with_id(format!("tracking:{}", mode.mode), &mode.label)
                    .checked(mode.active)
                    .build(app)?;
            tracking = tracking.item(&item);
        }
    }
    let tracking_menu = tracking.build()?;
    let mut presets = SubmenuBuilder::with_id(app, "presets-menu", "Recall preset")
        .enabled(!view.presets.is_empty());
    if view.presets.is_empty() {
        let empty = MenuItemBuilder::new("No presets saved")
            .enabled(false)
            .build(app)?;
        presets = presets.item(&empty);
    } else {
        for preset in &view.presets {
            let item = MenuItemBuilder::with_id(format!("preset:{}", preset.slot), &preset.label)
                .build(app)?;
            presets = presets.item(&item);
        }
    }
    let presets_menu = presets.build()?;
    let stop_tracking = MenuItemBuilder::with_id("stop-tracking", "Stop tracking")
        .enabled(view.stop_tracking_enabled)
        .build(app)?;
    let autostart_item = CheckMenuItemBuilder::with_id("autostart", "Start with Windows")
        .checked(autostart)
        .build(app)?;
    let updates = MenuItemBuilder::with_id("updates", "Check for updates").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
    MenuBuilder::new(app)
        .item(&show)
        .item(&status)
        .separator()
        .item(&wake_sleep)
        .item(&tracking_menu)
        .item(&presets_menu)
        .item(&stop_tracking)
        .separator()
        .item(&autostart_item)
        .item(&updates)
        .separator()
        .item(&quit)
        .build()
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn stop_preview(app: &AppHandle) {
    if let Some(controller) = app.try_state::<PreviewController>() {
        let status = controller.stop_if_active();
        app_log(app, &format!("preview stop ({})", status.state));
    }
}

fn tray_view(app: &AppHandle) -> Option<TrayView> {
    app.try_state::<TrayController>()
        .map(|controller| controller.view())
}

fn update_tray(app: &AppHandle, device: Option<&str>, state: Option<State>, error: Option<String>) {
    if let Some(controller) = app.try_state::<TrayController>() {
        {
            match controller.model.lock() {
                Ok(mut model) => {
                    model.clear_error();
                    if let (Some(device), Some(state)) = (device, state) {
                        model.state(device, state);
                    }
                    if let Some(error) = error {
                        model.fail(error);
                    }
                }
                Err(poisoned) => poisoned.into_inner().fail(error.unwrap_or_default()),
            }
        }
        controller.refresh();
    }
}

fn spawn_bridge_action<F>(app: &AppHandle, label: String, device: String, task: F)
where
    F: FnOnce(&DesktopBridge, &str) -> Result<CommandReply, BridgeError> + Send + 'static,
{
    let bridge = app
        .try_state::<DesktopState>()
        .ok_or_else(|| BridgeError::new("daemon", "the desktop state is unavailable"))
        .and_then(|state| state.bridge());
    let log = app
        .try_state::<DesktopState>()
        .map(|state| state.log.clone());
    match bridge {
        Ok(bridge) => {
            let handle = app.clone();
            let log = log.unwrap_or_default();
            let thread_label = label.clone();
            let thread_device = device.clone();
            let spawned = std::thread::Builder::new()
                .name("obsbot-tray-action".into())
                .spawn(move || match task(&bridge, &thread_device) {
                    Ok(reply) => {
                        log_to(&log, &format!("tray {thread_label} ok (rev {})", reply.rev));
                        let state = reply.state.clone();
                        update_tray(&handle, Some(&thread_device), state.clone(), None);
                        if let Some(state) = state {
                            let _ = handle.emit(
                                "bridge-event",
                                BridgeEvent::State {
                                    device: thread_device,
                                    rev: reply.rev,
                                    state,
                                },
                            );
                        }
                    }
                    Err(error) => {
                        log_to(&log, &format!("tray {thread_label} failed: {error}"));
                        update_tray(
                            &handle,
                            Some(&thread_device),
                            None,
                            Some(format!("{thread_label}: {error}")),
                        );
                    }
                });
            if let Err(error) = spawned {
                let message = format!("cannot start the tray action: {error}");
                app_log(app, &message);
                update_tray(app, None, None, Some(message));
            }
        }
        Err(error) => {
            let message = format!("{label}: {error}");
            app_log(app, &message);
            update_tray(app, None, None, Some(message));
        }
    }
}

fn handle_tray_menu(app: &AppHandle, id: &str) {
    match id {
        "show" => show_main(app),
        "wake-sleep" => {
            if let Some(view) = tray_view(app)
                && let Some(device) = view.device_id
            {
                let action = view.wake_action;
                if action == "sleep" {
                    stop_preview(app);
                }
                spawn_bridge_action(
                    app,
                    format!("action {action}"),
                    device,
                    move |bridge, device| bridge.act(device, action, serde_json::json!({})),
                );
            }
        }
        "stop-tracking" => {
            if let Some(view) = tray_view(app)
                && let Some(device) = view.device_id
            {
                spawn_bridge_action(
                    app,
                    "set tracking.mode static".into(),
                    device,
                    |bridge, device| {
                        bridge.set(device, "tracking.mode", Value::String("static".into()))
                    },
                );
            }
        }
        "autostart" => {
            let next = !autostart_enabled(app);
            match apply_autostart(app, next) {
                Ok(actual) => {
                    let _ = app.emit("autostart-changed", actual);
                }
                Err(error) => update_tray(app, None, None, Some(format!("autostart: {error}"))),
            }
            if let Some(controller) = app.try_state::<TrayController>() {
                controller.refresh();
            }
        }
        "updates" => spawn_update_check(app),
        "quit" => {
            app_log(app, "quit from tray");
            stop_preview(app);
            if let Some(runtime) = app.try_state::<Arc<DesktopRuntime>>() {
                runtime.quitting.store(true, Ordering::SeqCst);
            }
            app.exit(0);
        }
        other if other.starts_with("tracking:") => {
            let mode = other["tracking:".len()..].to_string();
            if let Some(view) = tray_view(app)
                && let Some(device) = view.device_id
            {
                let label = format!("set tracking.mode {mode}");
                spawn_bridge_action(app, label, device, move |bridge, device| {
                    bridge.set(device, "tracking.mode", Value::String(mode.clone()))
                });
            }
        }
        other if other.starts_with("preset:") => {
            let slot = other["preset:".len()..].parse::<u64>();
            if let (Ok(slot), Some(view)) = (slot, tray_view(app))
                && let Some(device) = view.device_id
            {
                let label = format!("recall preset slot {slot}");
                spawn_bridge_action(app, label, device, move |bridge, device| {
                    bridge.act(device, "preset.recall", serde_json::json!({ "slot": slot }))
                });
            }
        }
        _ => {}
    }
}

fn handle_tray_icon_event(event: &TrayIconEvent, tray: &TrayIcon) {
    match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
        | TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => show_main(tray.app_handle()),
        _ => {}
    }
}

fn spawn_update_check(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        match updater::check(&handle).await {
            Ok(Some(info)) => {
                app_log(
                    &handle,
                    &format!(
                        "update available: {} -> {}",
                        info.current_version, info.version
                    ),
                );
                let state_handle = handle.clone();
                match updater::install(&handle, move || {
                    stop_preview(&state_handle);
                    if let Some(state) = state_handle.try_state::<DesktopState>()
                        && let Ok(bridge) = state.bridge()
                    {
                        bridge.stop_embedded();
                    }
                })
                .await
                {
                    Ok(()) => app_log(&handle, "update installer launched"),
                    Err(error) => {
                        app_log(&handle, &format!("update install failed: {error}"));
                        update_tray(&handle, None, None, Some(format!("update: {error}")));
                    }
                }
            }
            Ok(None) => {
                app_log(
                    &handle,
                    &format!("up to date at {}", env!("CARGO_PKG_VERSION")),
                );
                let _ = handle.emit(
                    "tray-notice",
                    format!(
                        "OBSBot4Windows {} is up to date.",
                        env!("CARGO_PKG_VERSION")
                    ),
                );
            }
            Err(error) => {
                app_log(&handle, &format!("update check failed: {error}"));
                update_tray(&handle, None, None, Some(format!("update: {error}")));
            }
        }
    });
}

#[tauri::command]
fn bridge_hello(state: TauriState<'_, DesktopState>) -> Result<HelloOk, BridgeError> {
    let result = state.bridge()?.hello();
    match &result {
        Ok(_) => log_to(&state.log, "bridge hello ok"),
        Err(error) => log_to(&state.log, &format!("bridge hello failed: {error}")),
    }
    result
}

#[tauri::command]
fn bridge_get(
    state: TauriState<'_, DesktopState>,
    device: String,
    paths: Option<Vec<String>>,
) -> Result<StateReply, BridgeError> {
    let result = state.bridge()?.get(&device, paths);
    match &result {
        Ok(_) => log_to(&state.log, &format!("bridge get {device} ok")),
        Err(error) => log_to(&state.log, &format!("bridge get {device} failed: {error}")),
    }
    result
}

#[tauri::command]
fn bridge_set(
    state: TauriState<'_, DesktopState>,
    device: String,
    path: String,
    value: Value,
) -> Result<CommandReply, BridgeError> {
    let result = state.bridge()?.set(&device, &path, value);
    match &result {
        Ok(_) => log_to(&state.log, &format!("bridge set {path} ok")),
        Err(error) => log_to(&state.log, &format!("bridge set {path} failed: {error}")),
    }
    result
}

#[tauri::command]
fn bridge_do(
    state: TauriState<'_, DesktopState>,
    device: String,
    action: String,
    params: Value,
) -> Result<CommandReply, BridgeError> {
    let result = state.bridge()?.act(&device, &action, params);
    match &result {
        Ok(_) => log_to(&state.log, &format!("bridge action {action} ok")),
        Err(error) => log_to(
            &state.log,
            &format!("bridge action {action} failed: {error}"),
        ),
    }
    result
}

fn preview_conflict_apps(state: &State) -> Vec<String> {
    let own = std::env::current_exe().ok().and_then(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_ascii_lowercase())
    });
    let mut apps = Vec::new();
    if let Some(items) = state.at("on_air.apps").and_then(Value::as_array) {
        for item in items {
            let name = match item {
                Value::String(name) => Some(name.clone()),
                Value::Object(map) => map.get("name").and_then(Value::as_str).map(str::to_string),
                _ => None,
            };
            if let Some(name) = name {
                let lower = name.to_ascii_lowercase();
                if !name.is_empty()
                    && own.as_deref() != Some(lower.as_str())
                    && !apps.contains(&name)
                {
                    apps.push(name);
                }
            }
        }
    }
    apps.sort();
    apps
}

#[tauri::command]
fn preview_status(preview: TauriState<'_, PreviewController>) -> PreviewStatusReply {
    preview.status()
}

#[tauri::command]
fn preview_start(
    state: TauriState<'_, DesktopState>,
    preview: TauriState<'_, PreviewController>,
    device: Option<String>,
    confirmed: Option<bool>,
) -> Result<PreviewStatusReply, BridgeError> {
    if preview.is_active() {
        return Ok(preview.start());
    }
    let confirmed = confirmed.unwrap_or(false);
    if let Some(device) = device {
        let reply = state.bridge()?.get(
            &device,
            Some(vec![
                "asleep".to_string(),
                "on_air.apps".to_string(),
                "on_air.active".to_string(),
            ]),
        )?;
        if reply.state.asleep() {
            let status =
                preview.note_asleep("The camera is asleep. Wake it before starting the preview.");
            log_to(&state.log, "preview start blocked: camera asleep");
            return Ok(status);
        }
        let apps = preview_conflict_apps(&reply.state);
        if !apps.is_empty() && !confirmed {
            let status = preview.note_conflict(apps);
            log_to(&state.log, "preview start blocked: camera is in use");
            return Ok(status);
        }
    }
    let status = preview.start();
    log_to(&state.log, &format!("preview start ({})", status.state));
    Ok(status)
}

#[tauri::command]
fn preview_stop(
    state: TauriState<'_, DesktopState>,
    preview: TauriState<'_, PreviewController>,
) -> PreviewStatusReply {
    let status = preview.stop();
    log_to(&state.log, &format!("preview stop ({})", status.state));
    status
}

#[tauri::command]
fn preview_snapshot(
    state: TauriState<'_, DesktopState>,
    preview: TauriState<'_, PreviewController>,
) -> Result<PreviewSnapshotReply, BridgeError> {
    let snapshot = preview.snapshot();
    match &snapshot {
        Ok(reply) => log_to(&state.log, &format!("preview snapshot {}", reply.path)),
        Err(error) => log_to(&state.log, &format!("preview snapshot failed: {error}")),
    }
    snapshot
}

#[tauri::command]
fn preview_clear_blocked(preview: TauriState<'_, PreviewController>) -> PreviewStatusReply {
    preview.clear_blocked()
}

#[tauri::command]
fn diagnostics_info(
    state: TauriState<'_, DesktopState>,
    app: AppHandle,
) -> diagnostics::DiagnosticsReply {
    let (devices, report_error): (Vec<Device>, Option<String>) = match state.bridge() {
        Ok(bridge) => match bridge.hello() {
            Ok(hello) => (hello.devices, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        },
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    let autostart = autostart_enabled(&app);
    let reply = diagnostics::diagnostics_reply(
        env!("CARGO_PKG_VERSION"),
        &state.log,
        &devices,
        report_error,
        autostart,
    );
    log_to(&state.log, "diagnostics requested");
    reply
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, BridgeError> {
    let result = updater::check(&app).await;
    match &result {
        Ok(Some(info)) => app_log(&app, &format!("update check found {}", info.version)),
        Ok(None) => app_log(&app, "update check: up to date"),
        Err(error) => app_log(&app, &format!("update check failed: {error}")),
    }
    result
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), BridgeError> {
    let state_handle = app.clone();
    let result = updater::install(&app, move || {
        stop_preview(&state_handle);
        if let Some(state) = state_handle.try_state::<DesktopState>()
            && let Ok(bridge) = state.bridge()
        {
            bridge.stop_embedded();
        }
    })
    .await;
    match &result {
        Ok(()) => app_log(&app, "update installer launched"),
        Err(error) => app_log(&app, &format!("update install failed: {error}")),
    }
    result
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, BridgeError> {
    let actual = apply_autostart(&app, enabled)?;
    let _ = app.emit("autostart-changed", actual);
    if let Some(controller) = app.try_state::<TrayController>() {
        controller.refresh();
    }
    Ok(actual)
}

#[tauri::command]
fn open_external_link(app: AppHandle, url: String) -> Result<(), BridgeError> {
    match diagnostics::open_url(&url) {
        Ok(()) => {
            app_log(&app, &format!("opened link {url}"));
            Ok(())
        }
        Err(error) => {
            app_log(&app, &format!("open link failed: {error}"));
            Err(BridgeError::new("link", error))
        }
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let minimized = args.iter().any(|arg| arg == "--minimized");
    let endpoint = obsbot_proto::ipc::endpoint_path().unwrap_or_default();
    let parsed_fake = parse_fake_args(&args);
    let fake_preview = matches!(&parsed_fake, Ok(Some(_)));
    let bridge = match parsed_fake {
        Ok(fake) => DesktopBridge::new(endpoint.clone(), fake).map(Arc::new),
        Err(message) => Err(BridgeError::new("invalid", message)),
    };
    let owned = bridge
        .as_ref()
        .map(|bridge| bridge.owns_daemon())
        .unwrap_or(false);
    let watch_bridge = bridge.clone();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--minimized")
                .build(),
        )
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(|window, event| {
            if window.label() != MAIN_WINDOW {
                return;
            }
            if let WindowEvent::Resized(_) = event {
                if window.is_minimized().unwrap_or(false) {
                    stop_preview(window.app_handle());
                }
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle().clone();
                let quitting = app
                    .try_state::<Arc<DesktopRuntime>>()
                    .map(|runtime| runtime.quitting.load(Ordering::SeqCst))
                    .unwrap_or(false);
                if quitting {
                    return;
                }
                api.prevent_close();
                stop_preview(&app);
                let _ = window.hide();
                if let Some(runtime) = app.try_state::<Arc<DesktopRuntime>>()
                    && !runtime.close_hint_shown.swap(true, Ordering::SeqCst)
                {
                    let _ = app.emit("tray-notice", CLOSE_NOTICE);
                }
                app_log(&app, "window closed to tray");
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let log_dir = app
                .path()
                .app_log_dir()
                .unwrap_or_else(|_| std::env::temp_dir());
            let log = diagnostics::log_path(&log_dir);
            log_to(
                &log,
                &format!(
                    "started version {} endpoint {} embedded={owned} minimized={minimized}",
                    env!("CARGO_PKG_VERSION"),
                    endpoint.display()
                ),
            );
            let runtime = Arc::new(DesktopRuntime::new());
            app.manage(runtime.clone());
            app.manage(DesktopState {
                bridge,
                log: log.clone(),
            });
            let snapshots_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| log_dir.clone())
                .join("snapshots");
            app.manage(PreviewController::new(&handle, fake_preview, snapshots_dir));
            let initial_view = TrayModel::new().view();
            let menu = build_menu(&handle, &initial_view, autostart_enabled(&handle))?;
            let mut builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&menu)
                .tooltip(initial_view.tooltip.clone())
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| handle_tray_menu(app, event.id().as_ref()))
                .on_tray_icon_event(|tray, event| handle_tray_icon_event(&event, tray));
            if let Some(icon) = handle.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            let tray = builder.build(&handle)?;
            app.manage(TrayController {
                tray,
                model: Mutex::new(TrayModel::new()),
            });
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                let monitor = window
                    .current_monitor()
                    .ok()
                    .flatten()
                    .or_else(|| window.primary_monitor().ok().flatten());
                if let (Some(monitor), Ok(size)) = (monitor, window.inner_size()) {
                    let scale = monitor.scale_factor();
                    let work = monitor.work_area();
                    let current = (
                        f64::from(size.width) / scale,
                        f64::from(size.height) / scale,
                    );
                    let available = (
                        f64::from(work.size.width) / scale,
                        f64::from(work.size.height) / scale,
                    );
                    let fitted = fit_to_work_area(current, available);
                    if (fitted.0 - current.0).abs() > 0.5 || (fitted.1 - current.1).abs() > 0.5 {
                        let _ = window.set_size(LogicalSize::new(fitted.0, fitted.1));
                        let _ = window.center();
                    }
                }
                if minimized {
                    let _ = window.hide();
                }
            }
            if let Ok(bridge) = watch_bridge {
                let endpoint = bridge.endpoint().to_path_buf();
                let stop = runtime.stop.clone();
                let watch_handle = handle.clone();
                std::thread::Builder::new()
                    .name("obsbot-bridge-watch".into())
                    .spawn(move || {
                        watch_endpoint(endpoint, stop, move |event| {
                            if let Some(controller) = watch_handle.try_state::<TrayController>() {
                                {
                                    let mut model = match controller.model.lock() {
                                        Ok(model) => model,
                                        Err(poisoned) => poisoned.into_inner(),
                                    };
                                    match &event {
                                        BridgeEvent::Connected { hello } => {
                                            model.connected(&hello.devices, &hello.states);
                                        }
                                        BridgeEvent::Devices { devices } => {
                                            model.devices(devices);
                                        }
                                        BridgeEvent::State { device, state, .. } => {
                                            model.state(device, state.clone());
                                            if state.asleep()
                                                && let Some(controller) =
                                                    watch_handle.try_state::<PreviewController>()
                                            {
                                                controller.stop_if_active();
                                            }
                                        }
                                        BridgeEvent::Disconnected { message } => {
                                            model.disconnected(message);
                                        }
                                    }
                                }
                                controller.refresh();
                            }
                            let _ = watch_handle.emit("bridge-event", event);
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
            bridge_do,
            diagnostics_info,
            preview_status,
            preview_start,
            preview_stop,
            preview_snapshot,
            preview_clear_blocked,
            check_update,
            install_update,
            set_autostart,
            open_external_link
        ])
        .build(tauri::generate_context!())
        .expect("cannot build OBSBot4Windows");
    app.run(|app_handle, event| {
        if matches!(event, RunEvent::Exit) {
            stop_preview(app_handle);
            if let Some(runtime) = app_handle.try_state::<Arc<DesktopRuntime>>() {
                runtime.quitting.store(true, Ordering::SeqCst);
                runtime.stop.store(true, Ordering::SeqCst);
            }
            app_log(app_handle, "exit");
        }
    });
}
