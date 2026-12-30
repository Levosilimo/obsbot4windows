use crate::app::NativeApp;
use obsbot4windows_gui_core::model::RectF;
use obsbot4windows_gui_core::theme::{Color, Palette};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DEFAULT_PITCH, DeleteObject, FF_DONTCARE, FW_MEDIUM, FW_SEMIBOLD, HBRUSH, HDC, HFONT, HGDIOBJ,
    InvalidateRect, OPAQUE, OUT_DEFAULT_PRECIS, SetBkColor, SetBkMode, SetTextColor, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{EM_SETMARGINS, SetWindowTheme};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, EC_LEFTMARGIN, EC_RIGHTMARGIN, ES_AUTOHSCROLL, ES_LEFT,
    GWLP_USERDATA, GWLP_WNDPROC, GetParent, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, IsWindowVisible, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_KEYDOWN, WM_SETFONT, WS_CHILD, WS_TABSTOP,
};
use windows::core::{PCWSTR, w};

static ORIGINAL_EDIT_PROC: AtomicIsize = AtomicIsize::new(0);

const EM_SETSEL: u32 = 0x00B1;
const WM_MOUSEWHEEL: u32 = 0x020A;
const EN_CHANGE: u32 = 0x0300;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_TAB: u32 = 0x09;
const VK_A: u32 = 0x41;

pub struct EditLook {
    pub scale: f32,
    pub search: bool,
    pub dark: bool,
    pub palette: Palette,
}

pub struct EditChrome {
    edit: Option<HWND>,
    brush: Option<HBRUSH>,
    brush_color: u32,
    text_color: u32,
    font_scale: f32,
    medium: Option<HFONT>,
    semibold: Option<HFONT>,
    applied_font: Option<isize>,
    applied_theme: Option<bool>,
    margins_scale: f32,
    placed: Option<(i32, i32, i32, i32)>,
}

impl EditChrome {
    pub fn new(parent: HWND) -> Self {
        Self {
            edit: create_edit(parent),
            brush: None,
            brush_color: 0,
            text_color: 0,
            font_scale: 0.0,
            medium: None,
            semibold: None,
            applied_font: None,
            applied_theme: None,
            margins_scale: 0.0,
            placed: None,
        }
    }

    pub fn hwnd(&self) -> Option<HWND> {
        self.edit
    }

    pub fn release(&mut self) {
        if let Some(edit) = self.edit.take() {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(edit);
            }
        }
        self.delete_chrome();
    }

    fn delete_chrome(&mut self) {
        unsafe {
            if let Some(brush) = self.brush.take() {
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            if let Some(font) = self.medium.take() {
                let _ = DeleteObject(HGDIOBJ(font.0));
            }
            if let Some(font) = self.semibold.take() {
                let _ = DeleteObject(HGDIOBJ(font.0));
            }
        }
    }

    pub fn color_edit(&mut self, hdc: HDC, control: HWND, palette: Palette) -> Option<LRESULT> {
        let edit = self.edit?;
        if edit != control {
            return None;
        }
        let brush = self.ensure_brush(palette.subtle);
        unsafe {
            SetTextColor(hdc, colorref(palette.text));
            SetBkColor(hdc, colorref(palette.subtle));
            SetBkMode(hdc, OPAQUE);
        }
        Some(LRESULT(brush.0 as isize))
    }

    fn ensure_brush(&mut self, color: Color) -> HBRUSH {
        if self.brush_color != color.0 || self.brush.is_none() {
            unsafe {
                if let Some(old) = self.brush.take() {
                    let _ = DeleteObject(HGDIOBJ(old.0));
                }
                self.brush = Some(CreateSolidBrush(colorref(color)));
            }
            self.brush_color = color.0;
        }
        self.brush.unwrap_or_default()
    }

    fn ensure_fonts(&mut self, scale: f32) {
        if (self.font_scale - scale).abs() < 0.01
            && self.medium.is_some()
            && self.semibold.is_some()
        {
            return;
        }
        self.delete_chrome();
        self.font_scale = scale;
        unsafe {
            let height = -((12.0 * scale).round().max(10.0) as i32);
            self.medium = Some(CreateFontW(
                height,
                0,
                0,
                0,
                FW_MEDIUM.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                (DEFAULT_PITCH.0 as u32) | (FF_DONTCARE.0 as u32),
                w!("Segoe UI Variable Text"),
            ));
            self.semibold = Some(CreateFontW(
                height,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                (DEFAULT_PITCH.0 as u32) | (FF_DONTCARE.0 as u32),
                w!("Segoe UI Variable Text"),
            ));
        }
        self.applied_font = None;
    }

    fn ensure_style(&mut self, edit: HWND, scale: f32, dark: bool, palette: Palette) {
        self.ensure_fonts(scale);
        let mut changed = false;
        if self.brush_color != palette.subtle.0
            || self.text_color != palette.text.0
            || self.brush.is_none()
        {
            self.ensure_brush(palette.subtle);
            self.text_color = palette.text.0;
            changed = true;
        }
        if self.applied_theme != Some(dark) {
            self.applied_theme = Some(dark);
            unsafe {
                let theme = if dark { w!("DarkMode_CFD") } else { w!("CFD") };
                let _ = SetWindowTheme(edit, theme, None);
            }
            changed = true;
        }
        if (self.margins_scale - scale).abs() >= 0.01 {
            self.margins_scale = scale;
            let margin = (6.0 * scale).round().max(1.0) as u32 & 0xffff;
            let packed = (margin | (margin << 16)) as isize;
            unsafe {
                let _ = SendMessageW(
                    edit,
                    EM_SETMARGINS,
                    Some(WPARAM((EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize)),
                    Some(LPARAM(packed)),
                );
            }
        }
        if changed {
            unsafe {
                let _ = InvalidateRect(Some(edit), None, true);
                let _ = UpdateWindow(edit);
            }
        }
    }

    pub fn sync(
        &mut self,
        parent: HWND,
        rect: Option<RectF>,
        text: &str,
        look: &EditLook,
        syncing: &mut bool,
    ) {
        let Some(edit) = self.edit else {
            return;
        };
        let EditLook {
            scale,
            search,
            dark,
            palette,
        } = *look;
        self.ensure_style(edit, scale, dark, palette);
        let Some(rect) = rect else {
            unsafe {
                if IsWindowVisible(edit).as_bool() {
                    let _ = ShowWindow(edit, SW_HIDE);
                    if GetFocus() == edit {
                        let _ = SetFocus(Some(parent));
                    }
                }
            }
            self.placed = None;
            return;
        };
        let font = if search { self.medium } else { self.semibold };
        if let Some(font) = font
            && self.applied_font != Some(font.0 as isize)
        {
            self.applied_font = Some(font.0 as isize);
            unsafe {
                let _ = SendMessageW(
                    edit,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
        }
        unsafe {
            let x = (rect.x * scale).round() as i32;
            let y = (rect.y * scale).round() as i32;
            let width = (rect.w * scale).round().max(40.0) as i32;
            let height = (rect.h * scale).round().max(24.0) as i32;
            if self.placed != Some((x, y, width, height)) {
                self.placed = Some((x, y, width, height));
                let _ = SetWindowPos(
                    edit,
                    None,
                    x,
                    y,
                    width,
                    height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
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
}

fn colorref(color: Color) -> COLORREF {
    let (r, g, b) = color.channels();
    COLORREF(r as u32 | ((g as u32) << 8) | ((b as u32) << 16))
}

pub fn is_edit_notification(app: &NativeApp, notification: u32, control: HWND) -> bool {
    app.edit_hwnd() == Some(control) && notification == EN_CHANGE && !app.editing_sync_active()
}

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
        let _ = SetWindowTheme(edit, w!("DarkMode_CFD"), None);
        let _ = InvalidateRect(Some(edit), None, true);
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
        if message == WM_MOUSEWHEEL {
            let parent = GetParent(window).unwrap_or_default();
            let _ = SendMessageW(parent, message, Some(wparam), Some(lparam));
            return LRESULT(0);
        }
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
