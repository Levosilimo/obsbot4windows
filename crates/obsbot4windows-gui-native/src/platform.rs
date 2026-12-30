use crate::app::{AppConfig, AppGraphics, NativeApp};
use crate::app_log::{AppLog, AppPaths};
use crate::backend::BACKEND_MESSAGE;
use crate::preview::PREVIEW_MESSAGE;
use crate::tray::SHELL_MESSAGE;
use crate::updater::UPDATER_MESSAGE;
use crate::window_state::{minimum_track_size, window_startup_bounds};
use obsbot4windows_gui_core::host::Host;
use std::ffi::c_void;
use std::path::PathBuf;
use windows::Win32::Foundation::POINT;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1CreateFactory,
    ID2D1Factory,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{HDC, ScreenToClient, UpdateWindow};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DispatchMessageW,
    GWLP_USERDATA, GetClientRect, GetCursorPos, GetMessageW, GetWindowLongPtrW, ICON_BIG,
    ICON_SMALL, IDC_ARROW, KillTimer, LR_DEFAULTCOLOR, LoadCursorW, MINMAXINFO, MSG,
    PostQuitMessage, RegisterClassExW, SIZE_MINIMIZED, SPI_GETHIGHCONTRAST, SW_SHOW,
    SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, WINDOW_EX_STYLE, WM_ACTIVATE, WM_CHAR, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_GETOBJECT, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_PAINT,
    WM_RBUTTONDOWN, WM_SETFOCUS, WM_SETICON, WM_SETTINGCHANGE, WM_SIZE, WM_THEMECHANGED, WM_TIMER,
    WNDCLASSEXW, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW,
};
use windows::core::w;

pub const A11Y_MESSAGE: u32 = 0x8000 + 32;
const TOOLTIP_TIMER: usize = 1;
const TOOLTIP_DELAY_MS: u32 = 650;
const CHECK_TIMER: usize = 2;
const CHECK_TIMER_MS: u32 = 100;

pub fn set_check_timer(window: HWND, active: bool) {
    unsafe {
        if active {
            let _ = SetTimer(Some(window), CHECK_TIMER, CHECK_TIMER_MS, None);
        } else {
            let _ = KillTimer(Some(window), CHECK_TIMER);
        }
    }
}

pub fn now_ms() -> u64 {
    unsafe { GetTickCount64() }
}

pub fn system_preferences() -> (bool, bool) {
    unsafe {
        let mut info = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        let high_contrast = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            info.cbSize,
            Some(&mut info as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && (info.dwFlags.0 & HCF_HIGHCONTRASTON.0) != 0;
        let mut light_value: u32 = 1;
        let mut size = std::mem::size_of::<u32>() as u32;
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let value = w!("AppsUseLightTheme");
        let registry = RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut light_value as *mut _ as *mut c_void),
            Some(&mut size),
        );
        let dark = if registry.is_ok() {
            light_value == 0
        } else {
            false
        };
        (dark, high_contrast)
    }
}

pub fn run(
    light: Option<bool>,
    preview_enabled: bool,
    endpoint: PathBuf,
    fake: Option<Vec<String>>,
    minimized: bool,
) {
    let paths = AppPaths::discover();
    let log = AppLog::new(paths.log_file());
    let Some(_single_instance) = crate::instance::claim_single_instance() else {
        log.write("second instance focused the existing window");
        return;
    };
    log.write(&format!(
        "started version {} endpoint {} minimized {} fake {}",
        env!("CARGO_PKG_VERSION"),
        endpoint.display(),
        minimized,
        fake.is_some()
    ));
    let bounds = window_startup_bounds(&paths);
    let (system_dark, high_contrast) = system_preferences();
    let dark = light.unwrap_or(system_dark);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = match GetModuleHandleW(None) {
            Ok(instance) => instance,
            Err(error) => startup_failure(&log, &format!("module handle unavailable: {error}")),
        };
        let class_name = crate::instance::MAIN_CLASS;
        let window_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&window_class);
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
        let window = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("OBSBOT4Windows"),
            style,
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            None,
            None,
            Some(instance.into()),
            None,
        ) {
            Ok(window) => window,
            Err(error) => startup_failure(&log, &format!("window creation failed: {error}")),
        };
        apply_theme(window, dark);
        apply_window_icons(window, &log);
        let factory: ID2D1Factory = match D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
        {
            Ok(factory) => factory,
            Err(error) => startup_failure(&log, &format!("Direct2D factory unavailable: {error}")),
        };
        let target = match create_target(&factory, window) {
            Ok(target) => target,
            Err(error) => startup_failure(&log, &format!("render target unavailable: {error}")),
        };
        let dwrite: IDWriteFactory = match DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) {
            Ok(dwrite) => dwrite,
            Err(error) => {
                startup_failure(&log, &format!("DirectWrite factory unavailable: {error}"))
            }
        };
        let mut app = Box::new(NativeApp::new(
            AppGraphics {
                hwnd: window,
                target,
                dwrite,
            },
            AppConfig {
                dark,
                high_contrast,
                preview_enabled,
                endpoint,
                fake,
                paths,
                log,
            },
        ));
        let mut client = RECT::default();
        let _ = GetClientRect(window, &mut client);
        let width = (client.right - client.left).max(1) as u32;
        let height = (client.bottom - client.top).max(1) as u32;
        app.on_size(width, height, GetDpiForWindow(window));
        SetWindowLongPtrW(window, GWLP_USERDATA, &mut *app as *mut NativeApp as isize);
        app.start_backend();
        app.start_shell();
        if bounds.maximized {
            let _ = ShowWindow(window, SW_SHOWMAXIMIZED);
        } else if !minimized {
            let _ = ShowWindow(window, SW_SHOW);
            let _ = SetForegroundWindow(window);
        }
        if !minimized {
            let _ = UpdateWindow(window);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        drop(app);
        drop(factory);
    }
}

fn startup_failure(log: &AppLog, message: &str) -> ! {
    log.write(&format!("startup failed: {message}"));
    eprintln!("OBSBOT4Windows: {message}");
    std::process::exit(1);
}

unsafe fn create_target(
    factory: &ID2D1Factory,
    window: HWND,
) -> windows::core::Result<windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget> {
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut client) };
    let width = (client.right - client.left).max(1) as u32;
    let height = (client.bottom - client.top).max(1) as u32;
    let properties = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
        pixelFormat: windows::Win32::Graphics::Direct2D::Common::D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_IGNORE,
        },
        dpiX: 0.0,
        dpiY: 0.0,
        usage: D2D1_RENDER_TARGET_USAGE_NONE,
        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
    };
    let window_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
        hwnd: window,
        pixelSize: D2D_SIZE_U { width, height },
        presentOptions: D2D1_PRESENT_OPTIONS_NONE,
    };
    unsafe { factory.CreateHwndRenderTarget(&properties, &window_properties) }
}

unsafe fn apply_window_icons(hwnd: HWND, log: &AppLog) {
    const VER: u32 = 0x0003_0000;
    let big = include_bytes!("../../../packaging/windows/icon-app-256.png");
    let small = include_bytes!("../../../packaging/windows/icon-app-32.png");
    unsafe {
        match CreateIconFromResourceEx(big, true, VER, 256, 256, LR_DEFAULTCOLOR) {
            Ok(icon) => {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_BIG as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
            Err(error) => log.write(&format!("window icon failed: {error}")),
        }
        match CreateIconFromResourceEx(small, true, VER, 32, 32, LR_DEFAULTCOLOR) {
            Ok(icon) => {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_SMALL as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
            Err(error) => log.write(&format!("small window icon failed: {error}")),
        }
    }
}

pub unsafe fn apply_theme(hwnd: HWND, dark: bool) {
    let dark_value: i32 = if dark { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_value as *const _ as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
        let corners: i32 = 2;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corners as *const _ as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
        let backdrop: i32 = 2;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

fn pointer_position(lparam: LPARAM, scale: f32) -> (f32, f32) {
    let x = ((lparam.0 & 0xffff) as i16 as f32) / scale;
    let y = (((lparam.0 >> 16) & 0xffff) as i16 as f32) / scale;
    (x, y)
}

unsafe extern "system" fn wndproc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_NCCREATE {
            return DefWindowProcW(window, message, wparam, lparam);
        }
        let pointer = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut NativeApp;
        if pointer.is_null() {
            return DefWindowProcW(window, message, wparam, lparam);
        }
        let app = &mut *pointer;
        match message {
            WM_PAINT => {
                let mut paint = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
                let _ = windows::Win32::Graphics::Gdi::BeginPaint(window, &mut paint);
                app.paint();
                let _ = windows::Win32::Graphics::Gdi::EndPaint(window, &paint);
                LRESULT(0)
            }
            WM_GETOBJECT => match app.handle_getobject(wparam, lparam) {
                Some(result) => result,
                None => DefWindowProcW(window, message, wparam, lparam),
            },
            WM_COMMAND => {
                let control = HWND(lparam.0 as *mut c_void);
                let notification = ((wparam.0 >> 16) & 0xffff) as u32;
                if crate::ime::is_edit_notification(app, notification, control) {
                    if let Some(edit) = app.edit_hwnd()
                        && let Some(text) = crate::ime::edit_text(edit)
                    {
                        app.edit_text_changed(text);
                    }
                    return LRESULT(0);
                }
                DefWindowProcW(window, message, wparam, lparam)
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let hdc = HDC(wparam.0 as *mut c_void);
                let control = HWND(lparam.0 as *mut c_void);
                if let Some(result) = app.edit_color(hdc, control) {
                    result
                } else {
                    DefWindowProcW(window, message, wparam, lparam)
                }
            }
            WM_SETFOCUS => {
                app.a11y_focus(true);
                DefWindowProcW(window, message, wparam, lparam)
            }
            WM_KILLFOCUS => {
                let next = HWND(lparam.0 as *mut c_void);
                if app.edit_hwnd() != Some(next) {
                    app.a11y_focus(false);
                }
                DefWindowProcW(window, message, wparam, lparam)
            }
            WM_ACTIVATE => {
                app.on_window_active((wparam.0 & 0xffff) as u32 != 0);
                LRESULT(0)
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                app.refresh_system_preferences();
                DefWindowProcW(window, message, wparam, lparam)
            }
            value if value == A11Y_MESSAGE => {
                app.sync_a11y_actions();
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_SIZE => {
                if wparam.0 as u32 == SIZE_MINIMIZED {
                    app.on_minimize();
                    return LRESULT(0);
                }
                let mut rect = RECT::default();
                let _ = GetClientRect(window, &mut rect);
                let width = (rect.right - rect.left).max(1) as u32;
                let height = (rect.bottom - rect.top).max(1) as u32;
                app.on_size(width, height, GetDpiForWindow(window));
                app.request_redraw();
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let suggested = lparam.0 as *const RECT;
                if !suggested.is_null() {
                    let value = *suggested;
                    let _ = SetWindowPos(
                        window,
                        None,
                        value.left,
                        value.top,
                        value.right - value.left,
                        value.bottom - value.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                app.request_redraw();
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (x, y) = pointer_position(lparam, app.scale());
                app.pointer_move_at(x, y, now_ms());
                let _ = SetTimer(Some(window), TOOLTIP_TIMER, TOOLTIP_DELAY_MS, None);
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                let (x, y) = pointer_position(lparam, app.scale());
                app.pointer_right_down(x, y);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TOOLTIP_TIMER => {
                let _ = KillTimer(Some(window), TOOLTIP_TIMER);
                let mut point = POINT::default();
                if GetCursorPos(&mut point).is_ok() {
                    let _ = ScreenToClient(window, &mut point as *mut POINT);
                    let mut rect = RECT::default();
                    let _ = GetClientRect(window, &mut rect);
                    let inside = point.x >= rect.left
                        && point.x < rect.right
                        && point.y >= rect.top
                        && point.y < rect.bottom;
                    if inside {
                        app.tooltip_timer();
                    } else {
                        app.pointer_left();
                    }
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == CHECK_TIMER => {
                app.camera_check_timer();
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let (x, y) = pointer_position(lparam, app.scale());
                app.pointer_down(x, y);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                app.pointer_up();
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                let (x, y) = pointer_position(lparam, app.scale());
                app.pointer_double_click(x, y);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let virtual_key = wparam.0 as u32;
                let control_down = GetKeyState(VK_CONTROL.0 as i32) < 0;
                let shift_down = GetKeyState(VK_SHIFT.0 as i32) < 0;
                if control_down && virtual_key == 0x56 {
                    app.paste_clipboard();
                } else {
                    app.key_down_mod(virtual_key, shift_down);
                }
                LRESULT(0)
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(wparam.0 as u32)
                    && !ch.is_control()
                {
                    app.type_char(ch);
                }
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xffff) as i16 as f32;
                app.scroll(-delta / 120.0 * 64.0);
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let info = lparam.0 as *mut MINMAXINFO;
                if !info.is_null() {
                    let (width, height) = minimum_track_size(window);
                    (*info).ptMinTrackSize.x = width;
                    (*info).ptMinTrackSize.y = height;
                }
                LRESULT(0)
            }
            WM_EXITSIZEMOVE => {
                app.save_window_placement_now();
                LRESULT(0)
            }
            WM_CLOSE => {
                app.handle_close();
                LRESULT(0)
            }
            value if value == SHELL_MESSAGE => {
                app.sync_shell();
                LRESULT(0)
            }
            value if value == PREVIEW_MESSAGE => {
                app.sync_preview();
                app.camera_check_timer();
                app.request_redraw();
                LRESULT(0)
            }
            value if value == BACKEND_MESSAGE => {
                app.sync_backend();
                LRESULT(0)
            }
            value if value == UPDATER_MESSAGE => {
                app.sync_updater();
                LRESULT(0)
            }
            WM_DESTROY => {
                app.shutdown();
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}
