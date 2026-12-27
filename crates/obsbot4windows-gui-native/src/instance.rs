use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
};
use windows::core::w;

pub const MAIN_CLASS: windows::core::PCWSTR = w!("ObsbotNativeDialogGui");
const MUTEX_NAME: windows::core::PCWSTR = w!("Local\\Obsbot4WindowsNativeGui");

pub struct SingleInstance {
    handle: HANDLE,
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

pub fn claim_single_instance() -> Option<SingleInstance> {
    let handle = unsafe { CreateMutexW(None, false, MUTEX_NAME) };
    match handle {
        Ok(handle) => {
            let error = unsafe { GetLastError() };
            if error == ERROR_ALREADY_EXISTS {
                unsafe {
                    let _ = CloseHandle(handle);
                }
                focus_existing();
                None
            } else {
                Some(SingleInstance { handle })
            }
        }
        Err(_) => Some(SingleInstance {
            handle: HANDLE::default(),
        }),
    }
}

pub fn focus_existing() -> bool {
    for attempt in 0..40 {
        let window = unsafe { FindWindowW(MAIN_CLASS, None) };
        if let Ok(window) = window
            && !window.0.is_null()
        {
            unsafe {
                let restored = IsIconic(window).as_bool();
                let _ = ShowWindow(window, if restored { SW_RESTORE } else { SW_SHOW });
                let _ = SetForegroundWindow(window);
            }
            return true;
        }
        if attempt < 39 {
            thread::sleep(Duration::from_millis(50));
        }
    }
    false
}
