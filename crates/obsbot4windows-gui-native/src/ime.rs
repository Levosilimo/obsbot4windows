use crate::app::NativeApp;
use obsbot4windows_gui_core::model::RectF;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, ES_AUTOHSCROLL, ES_LEFT, GWLP_USERDATA, GWLP_WNDPROC,
    GetParent, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, SW_HIDE,
    SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_KEYDOWN, WS_CHILD, WS_TABSTOP,
};
use windows::core::{PCWSTR, w};

static ORIGINAL_EDIT_PROC: AtomicIsize = AtomicIsize::new(0);

const EM_SETSEL: u32 = 0x00B1;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_TAB: u32 = 0x09;
const VK_A: u32 = 0x41;

pub fn create_edit(parent: HWND) -> Option<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32 | ES_LEFT as u32),
            0,
            0,
            10,
            10,
            Some(parent),
            None,
            Some(instance.into()),
            None,
        )
        .ok()?;
        let previous =
            SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as usize as isize);
        ORIGINAL_EDIT_PROC.store(previous, Ordering::SeqCst);
        Some(edit)
    }
}

unsafe extern "system" fn edit_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_KEYDOWN {
            let key = wparam.0 as u32;
            if key == VK_RETURN || key == VK_ESCAPE || key == VK_TAB {
                let parent = GetParent(window).unwrap_or_default();
                let pointer = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut NativeApp;
                if !pointer.is_null() {
                    let app = &mut *pointer;
                    let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                    app.key_down_mod(key, shift);
                }
                return LRESULT(0);
            }
            let control_down = GetKeyState(VK_CONTROL.0 as i32) < 0;
            if control_down && key == VK_A {
                let _ = SendMessageW(window, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                return LRESULT(0);
            }
        }
        forward_edit(window, message, wparam, lparam)
    }
}

fn forward_edit(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let original = ORIGINAL_EDIT_PROC.load(Ordering::SeqCst);
    if original == 0 {
        return LRESULT(0);
    }
    unsafe {
        let proc: windows::Win32::UI::WindowsAndMessaging::WNDPROC = std::mem::transmute(original);
        CallWindowProcW(proc, window, message, wparam, lparam)
    }
}

pub fn edit_text(edit: HWND) -> Option<String> {
    unsafe {
        let length = GetWindowTextLengthW(edit) as usize;
        if length == 0 {
            return Some(String::new());
        }
        let mut buffer = vec![0u16; length + 1];
        let copied = GetWindowTextW(edit, &mut buffer) as usize;
        Some(String::from_utf16_lossy(&buffer[..copied]))
    }
}

pub fn sync(
    edit: HWND,
    parent: HWND,
    rect: Option<RectF>,
    scale: f32,
    text: &str,
    syncing: &mut bool,
) {
    unsafe {
        let Some(rect) = rect else {
            if IsWindowVisible(edit).as_bool() {
                let _ = ShowWindow(edit, SW_HIDE);
                let _ = SetFocus(Some(parent));
            }
            return;
        };
        let x = (rect.x * scale).round() as i32;
        let y = (rect.y * scale).round() as i32;
        let width = (rect.w * scale).round().max(40.0) as i32;
        let height = (rect.h * scale).round().max(24.0) as i32;
        let _ = SetWindowPos(
            edit,
            None,
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let current = edit_text(edit).unwrap_or_default();
        if current != text {
            *syncing = true;
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let _ = SetWindowTextW(edit, PCWSTR(wide.as_ptr()));
            let end = text.encode_utf16().count() as isize;
            let _ = SendMessageW(
                edit,
                EM_SETSEL,
                Some(WPARAM(end as usize)),
                Some(LPARAM(end)),
            );
            *syncing = false;
        }
        if !IsWindowVisible(edit).as_bool() {
            let _ = ShowWindow(edit, SW_SHOW);
        }
        if GetFocus() != edit {
            let _ = SetFocus(Some(edit));
        }
    }
}
