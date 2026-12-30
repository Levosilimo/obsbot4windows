use crate::app_log::AppPaths;
use obsbot4windows_gui_core::shell::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, WindowPlacement};
use std::ffi::c_void;
use std::fs;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowRect, IsIconic, IsZoomed, SPI_GETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW, WINDOWPLACEMENT,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartupBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

pub fn window_startup_bounds(paths: &AppPaths) -> StartupBounds {
    let placement = fs::read_to_string(paths.window_file())
        .map(|text| WindowPlacement::decode(&text))
        .unwrap_or_default();
    let scale = unsafe { GetDpiForSystem() }.max(96) as f64 / 96.0;
    let mut work = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut work as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .is_ok();
    let (origin, size) = if ok && work.right > work.left && work.bottom > work.top {
        (
            (work.left as f64 / scale, work.top as f64 / scale),
            (
                (work.right - work.left) as f64 / scale,
                (work.bottom - work.top) as f64 / scale,
            ),
        )
    } else {
        ((0.0, 0.0), (1920.0, 1040.0))
    };
    let preferences = fs::read_to_string(paths.preferences_file())
        .map(|text| obsbot4windows_gui_core::preferences::AppPreferences::decode(&text))
        .unwrap_or_default();
    let mut fitted = placement.clamped(origin, size);
    if preferences.compact_mode {
        fitted.width = fitted.width.min(760.0);
        fitted.x = fitted.x.clamp(
            origin.0,
            (origin.0 + size.0 - fitted.width - 32.0).max(origin.0),
        );
    }
    StartupBounds {
        x: (fitted.x * scale).round() as i32,
        y: (fitted.y * scale).round() as i32,
        width: (fitted.width * scale).round() as i32,
        height: (fitted.height * scale).round() as i32,
        maximized: fitted.maximized,
    }
}

pub fn persist_window_placement(hwnd: HWND, paths: &AppPaths) -> bool {
    let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f64 / 96.0;
    let mut placement = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    if unsafe { GetWindowPlacement(hwnd, &mut placement) }.is_err() {
        return false;
    }
    let maximized = unsafe { IsZoomed(hwnd) }.as_bool();
    let minimized = unsafe { IsIconic(hwnd) }.as_bool();
    let rect = if maximized || minimized {
        placement.rcNormalPosition
    } else {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return false;
        }
        rect
    };
    let saved = WindowPlacement {
        x: rect.left as f64 / scale,
        y: rect.top as f64 / scale,
        width: (rect.right - rect.left) as f64 / scale,
        height: (rect.bottom - rect.top) as f64 / scale,
        maximized,
    };
    if let Some(parent) = paths.window_file().parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(paths.window_file(), saved.encode()).is_ok()
}

pub fn minimum_track_size(hwnd: HWND) -> (i32, i32) {
    let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f64 / 96.0;
    (
        (MIN_WINDOW_WIDTH * scale).round() as i32,
        (MIN_WINDOW_HEIGHT * scale).round() as i32,
    )
}
