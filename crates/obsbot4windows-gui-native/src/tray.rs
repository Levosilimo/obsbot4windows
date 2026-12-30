use obsbot4windows_gui_core::shell::{TrayIconState, TrayState};
use std::sync::{Arc, Mutex};
use tray_icon::menu::{
    CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const SHELL_MESSAGE: u32 = WM_APP + 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellEvent {
    Show,
    Menu(String),
}

pub type ShellQueue = Arc<Mutex<Vec<ShellEvent>>>;

pub fn install_event_bridge(hwnd: HWND) -> ShellQueue {
    let queue: ShellQueue = Arc::new(Mutex::new(Vec::new()));
    let raw = hwnd.0 as isize;
    let tray_queue = Arc::clone(&queue);
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
        | TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => {
            crate::sync::lock(&tray_queue).push(ShellEvent::Show);
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut core::ffi::c_void)),
                    SHELL_MESSAGE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
        _ => {}
    }));
    let menu_queue = Arc::clone(&queue);
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        crate::sync::lock(&menu_queue).push(ShellEvent::Menu(event.id.0));
        unsafe {
            let _ = PostMessageW(
                Some(HWND(raw as *mut core::ffi::c_void)),
                SHELL_MESSAGE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    })));
    queue
}

pub struct TrayController {
    tray: TrayIcon,
    last_menu: Option<(TrayState, bool)>,
    last_tooltip: Option<String>,
    last_icon: Option<TrayIconState>,
}

impl TrayController {
    pub fn new(initial: &TrayState, autostart: bool) -> Result<Self, String> {
        let menu = build_tray_menu(initial, autostart)?;
        let icon = state_icon(initial.icon_state)?;
        let tray = TrayIconBuilder::new()
            .with_id("obsbot4windows-native-tray")
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .with_tooltip(initial.tooltip.as_str())
            .with_menu_on_left_click(false)
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            tray,
            last_menu: Some((initial.clone(), autostart)),
            last_tooltip: Some(initial.tooltip.clone()),
            last_icon: Some(initial.icon_state),
        })
    }

    pub fn sync(&mut self, view: &TrayState, autostart: bool) -> Result<(), String> {
        if self
            .last_menu
            .as_ref()
            .is_none_or(|(last, last_autostart)| *last_autostart != autostart || last != view)
        {
            let menu = build_tray_menu(view, autostart)?;
            self.tray.set_menu(Some(Box::new(menu)));
            self.last_menu = Some((view.clone(), autostart));
        }
        if self.last_tooltip.as_deref() != Some(view.tooltip.as_str()) {
            self.tray
                .set_tooltip(Some(view.tooltip.as_str()))
                .map_err(|error| error.to_string())?;
            self.last_tooltip = Some(view.tooltip.clone());
        }
        if self.last_icon != Some(view.icon_state) {
            self.tray
                .set_icon(Some(state_icon(view.icon_state)?))
                .map_err(|error| error.to_string())?;
            self.last_icon = Some(view.icon_state);
        }
        Ok(())
    }
}

pub fn release_event_handlers() {
    tray_icon::TrayIconEvent::set_event_handler(Option::<fn(TrayIconEvent)>::None);
    tray_icon::menu::MenuEvent::set_event_handler(None);
}

fn build_tray_menu(view: &TrayState, autostart: bool) -> Result<Menu, String> {
    let menu = Menu::new();
    let show = MenuItem::with_id("show", "Show OBSBot4Windows", true, None);
    let status = MenuItem::with_id("status", format!("Status: {}", view.status), false, None);
    let wake_sleep = MenuItem::with_id("wake-sleep", view.wake_label, view.action_enabled, None);
    let tracking = Submenu::with_id(
        "tracking-menu",
        "Tracking mode",
        !view.tracking_modes.is_empty(),
    );
    if view.tracking_modes.is_empty() {
        tracking
            .append(&MenuItem::new("No tracking modes available", false, None))
            .map_err(|error| error.to_string())?;
    } else {
        for mode in &view.tracking_modes {
            tracking
                .append(&CheckMenuItem::with_id(
                    format!("tracking:{}", mode.key),
                    &mode.label,
                    true,
                    mode.active,
                    None,
                ))
                .map_err(|error| error.to_string())?;
        }
    }
    let presets = Submenu::with_id("presets-menu", "Recall preset", !view.presets.is_empty());
    if view.presets.is_empty() {
        presets
            .append(&MenuItem::new("No presets saved", false, None))
            .map_err(|error| error.to_string())?;
    } else {
        for preset in &view.presets {
            presets
                .append(&MenuItem::with_id(
                    format!("preset:{}", preset.key),
                    &preset.label,
                    true,
                    None,
                ))
                .map_err(|error| error.to_string())?;
        }
    }
    let stop_tracking = MenuItem::with_id(
        "stop-tracking",
        "Stop tracking",
        view.stop_tracking_enabled,
        None,
    );
    let autostart_item =
        CheckMenuItem::with_id("autostart", "Start with Windows", true, autostart, None);
    let updates_label = if view.update_busy {
        "Updating…"
    } else {
        "Check for updates"
    };
    let updates = MenuItem::with_id("updates", updates_label, !view.update_busy, None);
    let quit = MenuItem::with_id("quit", "Quit", true, None);
    let separator_one = PredefinedMenuItem::separator();
    let separator_two = PredefinedMenuItem::separator();
    let separator_three = PredefinedMenuItem::separator();
    let install_update = view.update_available.as_ref().map(|version| {
        MenuItem::with_id(
            "updates-install",
            format!("Install update v{version}"),
            !view.update_busy,
            None,
        )
    });
    for item in [
        &show as &dyn IsMenuItem,
        &status,
        &separator_one,
        &wake_sleep,
        &tracking,
        &presets,
        &stop_tracking,
        &separator_two,
        &autostart_item,
    ] {
        menu.append(item).map_err(|error| error.to_string())?;
    }
    if let Some(item) = &install_update {
        menu.append(item).map_err(|error| error.to_string())?;
    }
    for item in [&updates as &dyn IsMenuItem, &separator_three, &quit] {
        menu.append(item).map_err(|error| error.to_string())?;
    }
    Ok(menu)
}

fn state_icon(state: TrayIconState) -> Result<Icon, String> {
    const SIZE: u32 = 32;
    let pixels: &[u8] = match state {
        TrayIconState::Disconnected => {
            include_bytes!("../../../packaging/windows/icon-tray-disconnected.rgba")
        }
        TrayIconState::Connected => {
            include_bytes!("../../../packaging/windows/icon-tray-connected.rgba")
        }
        TrayIconState::Asleep => include_bytes!("../../../packaging/windows/icon-tray-asleep.rgba"),
        TrayIconState::OnAir => include_bytes!("../../../packaging/windows/icon-tray-onair.rgba"),
        TrayIconState::Error => include_bytes!("../../../packaging/windows/icon-tray-error.rgba"),
    };
    Icon::from_rgba(pixels.to_vec(), SIZE, SIZE).map_err(|error| error.to_string())
}
