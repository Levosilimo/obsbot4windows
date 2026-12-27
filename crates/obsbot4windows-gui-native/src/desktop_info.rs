use crate::app_log::AppLog;
use crate::autostart::autostart_enabled;
use obsbot4windows_gui_core::model::{ConnectionState, State};
use obsbot4windows_gui_core::shell::{DiagnosticsData, sanitized_report};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

pub fn current_diagnostics(state: &State, log: &AppLog) -> DiagnosticsData {
    DiagnosticsData {
        version: env!("CARGO_PKG_VERSION").to_string(),
        log_path: log.path().display().to_string(),
        log_tail: log.tail(),
        report: sanitized_report(&state.devices),
        report_error: match &state.connection {
            ConnectionState::Disconnected(message) => Some(message.clone()),
            ConnectionState::Connecting => Some("daemon not connected yet".into()),
            ConnectionState::Connected => None,
        },
        autostart: autostart_enabled(),
        ..DiagnosticsData::default()
    }
}

pub fn launch_project_link(url: &str) -> Result<(), String> {
    if !DiagnosticsData::allowed_link(url) {
        return Err("the URL is not an allowed project link".into());
    }
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!(
            "cannot open the link (shell result {})",
            result.0 as isize
        ))
    }
}
