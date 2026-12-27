use crate::app::{AppConfig, AppGraphics, NativeApp};
use crate::app_log::{AppLog, AppPaths};
use crate::backend::BACKEND_MESSAGE;
use crate::preview::PREVIEW_MESSAGE;
use crate::tray::SHELL_MESSAGE;
use crate::window_state::{minimum_track_size, window_startup_bounds};
use obsbot4windows_gui_core::host::Host;
use std::ffi::c_void;
use std::path::PathBuf;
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
use windows::Win32::Graphics::Gdi::UpdateWindow;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetClientRect, GetMessageW,
    GetWindowLongPtrW, IDC_ARROW, LoadCursorW, MINMAXINFO, MSG, PostQuitMessage, RegisterClassExW,
    SIZE_MINIMIZED, SW_SHOW, SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_CHAR,
    WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_GETMINMAXINFO,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_PAINT,
    WM_SIZE, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};
use windows::core::w;

pub fn run(
    light: bool,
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
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(None).expect("module handle");
        let class_name = crate::instance::MAIN_CLASS;
        let window_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&window_class);
        let style = WS_OVERLAPPEDWINDOW;
        let window = CreateWindowExW(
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
        )
        .expect("window");
        apply_theme(window, !light);
        let factory: ID2D1Factory =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).expect("d2d factory");
        let target = create_target(&factory, window);
        let dwrite: IDWriteFactory =
            DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).expect("dwrite");
        let mut app = Box::new(NativeApp::new(
            AppGraphics {
                hwnd: window,
                target,
                dwrite,
            },
            AppConfig {
                light,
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

unsafe fn create_target(
    factory: &ID2D1Factory,
    window: HWND,
) -> windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget {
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
    unsafe {
        factory
            .CreateHwndRenderTarget(&properties, &window_properties)
            .expect("render target")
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
                app.pointer_move(x, y);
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
            WM_KEYDOWN => {
                let virtual_key = wparam.0 as u32;
                let control_down = GetKeyState(VK_CONTROL.0 as i32) < 0;
                if control_down && virtual_key == 0x56 {
                    app.paste_clipboard();
                } else {
                    app.key_down(virtual_key);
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
                app.request_redraw();
                LRESULT(0)
            }
            value if value == BACKEND_MESSAGE => {
                app.sync_backend();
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
