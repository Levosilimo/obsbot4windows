use crate::hresult::open_error;
use obsbot_device::contract::CameraError;
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

pub struct ComSession {
    owned: bool,
}

impl ComSession {
    pub fn start() -> Result<Self, CameraError> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self { owned: true })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self { owned: false })
        } else {
            Err(open_error(hr.0, &hr.message()).into_camera("COM initialization"))
        }
    }
}

impl Drop for ComSession {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() };
        }
    }
}
