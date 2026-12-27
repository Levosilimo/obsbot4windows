use obsbot_device::contract::CameraError;
use obsbot_device::contract::camera::Result;
use std::fmt;
use std::time::Duration;
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::PCWSTR;

pub const NODE_LOCK_WAIT: Duration = Duration::from_secs(5);

fn lock_name(instance: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in instance.to_ascii_lowercase().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("Local\\obsbot4windows-camera-{hash:016x}")
}

pub struct NamedLock {
    instance: String,
    handle: Option<HANDLE>,
    held: bool,
}

impl fmt::Debug for NamedLock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NamedLock")
            .field("instance", &self.instance)
            .field("held", &self.held)
            .finish()
    }
}

unsafe impl Send for NamedLock {}

impl NamedLock {
    pub fn for_camera(instance: &str) -> Self {
        Self {
            instance: instance.to_string(),
            handle: None,
            held: false,
        }
    }

    fn handle(&mut self) -> Result<HANDLE> {
        if let Some(handle) = self.handle {
            return Ok(handle);
        }
        let wide: Vec<u16> = lock_name(&self.instance)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let handle = unsafe { CreateMutexW(None, false, PCWSTR::from_raw(wide.as_ptr())) }
            .map_err(|error| {
                CameraError::Io(format!("opening the camera lock for Windows: {error}"))
            })?;
        self.handle = Some(handle);
        Ok(handle)
    }

    pub fn hold(&mut self) -> Result<()> {
        self.hold_for(NODE_LOCK_WAIT)
    }

    pub fn hold_for(&mut self, wait: Duration) -> Result<()> {
        if self.held {
            return Ok(());
        }
        let handle = self.handle()?;
        let millis = wait.as_millis().min(u128::from(u32::MAX)) as u32;
        let event = unsafe { WaitForSingleObject(handle, millis) };
        if event == WAIT_OBJECT_0 || event == WAIT_ABANDONED {
            self.held = true;
            Ok(())
        } else if event == WAIT_TIMEOUT {
            Err(CameraError::Locked)
        } else {
            Err(CameraError::Io(format!(
                "waiting for the camera lock returned {event:?}"
            )))
        }
    }

    pub fn release(&mut self) {
        if let Some(handle) = self.handle
            && self.held
        {
            let _ = unsafe { ReleaseMutex(handle) };
            self.held = false;
        }
    }
}

impl Drop for NamedLock {
    fn drop(&mut self) {
        self.release();
        if let Some(handle) = self.handle.take() {
            let _ = unsafe { CloseHandle(handle) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn the_camera_lock_name_is_stable_and_case_insensitive() {
        assert_eq!(lock_name("USB\\A"), lock_name("usb\\a"));
        assert_ne!(lock_name("USB\\A"), lock_name("USB\\B"));
        assert!(lock_name("USB\\A").starts_with("Local\\obsbot4windows-camera-"));
    }

    #[test]
    fn node_lock_wait_is_five_seconds() {
        assert_eq!(NODE_LOCK_WAIT, Duration::from_secs(5));
    }

    #[test]
    fn a_second_holder_waits_until_the_first_releases() {
        let instance = "USB\\VID_3564&PID_FEF9&MI_00\\8&34A56107&0&0000";
        let mut first = NamedLock::for_camera(instance);
        assert_eq!(first.hold_for(Duration::from_millis(200)), Ok(()));
        assert_eq!(first.hold_for(Duration::from_millis(50)), Ok(()));
        let blocked = thread::spawn(move || {
            let mut second = NamedLock::for_camera(instance);
            second.hold_for(Duration::from_millis(150))
        });
        assert_eq!(
            blocked.join().expect("wait thread"),
            Err(CameraError::Locked)
        );
        first.release();
        let mut third = NamedLock::for_camera(instance);
        assert_eq!(third.hold_for(Duration::from_millis(200)), Ok(()));
        third.release();
    }

    #[test]
    fn different_cameras_do_not_share_a_lock() {
        let mut first = NamedLock::for_camera("USB\\VID_3564&PID_FEF9&MI_00\\one");
        let mut second = NamedLock::for_camera("USB\\VID_3564&PID_FEF9&MI_00\\two");
        assert_eq!(first.hold_for(Duration::from_millis(50)), Ok(()));
        assert_eq!(second.hold_for(Duration::from_millis(50)), Ok(()));
        first.release();
        second.release();
    }
}
