use crate::device_path::directshow_matches;
use crate::windows::mf::MfSession;
use obsbot_device::contract::camera::Result;
use obsbot_device::contract::{CameraError, OnAir};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::MediaFoundation::{
    IMFSensorActivitiesReport, IMFSensorActivitiesReportCallback,
    IMFSensorActivitiesReportCallback_Impl, IMFShutdown, MFCreateSensorActivityMonitor,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Interface, PWSTR, Ref, implement};

type Outcome = (bool, Vec<String>);
type Shared = Arc<(Mutex<Option<Outcome>>, Condvar)>;

#[implement(IMFSensorActivitiesReportCallback)]
struct ActivityCallback {
    link: String,
    shared: Shared,
}

fn text_until_nul(buffer: &[u16]) -> String {
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn process_name(pid: u32) -> Option<String> {
    if pid == 0 || pid == std::process::id() {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    let result = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR::from_raw(buffer.as_mut_ptr()),
            &mut length,
        )
    };
    let _ = unsafe { CloseHandle(handle) };
    result.ok()?;
    let full = String::from_utf16_lossy(&buffer[..length as usize]);
    Some(full.rsplit('\\').next().unwrap_or(&full).to_string())
}

impl IMFSensorActivitiesReportCallback_Impl for ActivityCallback_Impl {
    fn OnActivitiesReport(
        &self,
        report: Ref<IMFSensorActivitiesReport>,
    ) -> windows::core::Result<()> {
        let report = report.ok()?;
        let count = unsafe { report.GetCount() }?;
        for index in 0..count {
            let Ok(activity) = (unsafe { report.GetActivityReport(index) }) else {
                continue;
            };
            let mut buffer = [0u16; 1024];
            let mut written = 0u32;
            if unsafe { activity.GetSymbolicLink(&mut buffer, &mut written) }.is_err() {
                continue;
            }
            let link = text_until_nul(&buffer);
            if !directshow_matches(&self.link, &link) {
                continue;
            }
            let processes = unsafe { activity.GetProcessCount() }.unwrap_or(0);
            let mut active = false;
            let mut apps = Vec::new();
            for process_index in 0..processes {
                let Ok(process) = (unsafe { activity.GetProcessActivity(process_index) }) else {
                    continue;
                };
                let pid = unsafe { process.GetProcessId() }.unwrap_or(0);
                if unsafe { process.GetStreamingState() }
                    .map(|state| state.as_bool())
                    .unwrap_or(false)
                {
                    active = true;
                }
                if let Some(name) = process_name(pid)
                    && !apps.contains(&name)
                {
                    apps.push(name);
                }
            }
            apps.sort();
            if let Ok(mut outcome) = self.shared.0.lock() {
                *outcome = Some((active, apps));
            }
            self.shared.1.notify_all();
            break;
        }
        Ok(())
    }
}

pub fn query(link: &str) -> Result<OnAir> {
    let _session = MfSession::start()?;
    let shared: Shared = Arc::new((Mutex::new(None), Condvar::new()));
    let callback: IMFSensorActivitiesReportCallback = ActivityCallback {
        link: link.to_string(),
        shared: Arc::clone(&shared),
    }
    .into();
    let monitor = unsafe { MFCreateSensorActivityMonitor(&callback) }.map_err(|error| {
        CameraError::Io(format!("creating the sensor activity monitor: {error}"))
    })?;
    unsafe { monitor.Start() }.map_err(|error| {
        CameraError::Io(format!("starting the sensor activity monitor: {error}"))
    })?;
    let outcome = {
        let (lock, signal) = &*shared;
        let guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let (guard, _) = signal
            .wait_timeout_while(guard, Duration::from_millis(500), |value| value.is_none())
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.clone()
    };
    let _ = unsafe { monitor.Stop() };
    if let Ok(shutdown) = monitor.cast::<IMFShutdown>() {
        let _ = unsafe { shutdown.Shutdown() };
    }
    Ok(match outcome {
        Some((active, apps)) => OnAir { active, apps },
        None => OnAir::default(),
    })
}
