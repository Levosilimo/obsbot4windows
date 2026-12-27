use obsbot_proto::{Device, Support, Usb};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const README_URL: &str = "https://github.com/Levosilimo/obsbot4windows#readme";
pub const LIMITATIONS_URL: &str =
    "https://github.com/Levosilimo/obsbot4windows/blob/main/README.md#known-limitations";
pub const RELEASES_URL: &str = "https://github.com/Levosilimo/obsbot4windows/releases";
const MAX_LOG_LINES: usize = 200;
const MAX_LOG_BYTES: u64 = 1_048_576;

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticsReply {
    pub version: String,
    pub log_path: String,
    pub logs: String,
    pub report: String,
    pub report_error: Option<String>,
    pub autostart: bool,
    pub readme_url: String,
    pub limitations_url: String,
    pub releases_url: String,
}

#[derive(Serialize)]
struct ReportEntry<'a> {
    model: &'a str,
    support: &'a Support,
    firmware: &'a Option<String>,
    video_node: &'a Option<String>,
    usb: &'a Usb,
}

#[derive(Serialize)]
struct Report<'a> {
    devices: Vec<ReportEntry<'a>>,
}

pub fn log_path(log_dir: &Path) -> PathBuf {
    log_dir.join("obsbot4windows-gui.log")
}

pub fn append_log(path: &Path, message: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_LOG_BYTES) {
        let rotated = path.with_extension("old.log");
        let _ = fs::remove_file(&rotated);
        let _ = fs::rename(path, rotated);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let _ = writeln!(file, "{timestamp} {message}");
    }
}

pub fn read_log_tail(path: &Path) -> String {
    let text = match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => return String::new(),
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(MAX_LOG_LINES);
    lines[start..].join("\n")
}

pub fn device_report(devices: &[Device]) -> String {
    let entries: Vec<ReportEntry<'_>> = devices
        .iter()
        .map(|device| ReportEntry {
            model: &device.model,
            support: &device.support,
            firmware: &device.firmware,
            video_node: &device.video_node,
            usb: &device.usb,
        })
        .collect();
    serde_json::to_string_pretty(&Report { devices: entries }).expect("a device report serializes")
}

pub fn diagnostics_reply(
    version: &str,
    log_path: &Path,
    devices: &[Device],
    report_error: Option<String>,
    autostart: bool,
) -> DiagnosticsReply {
    DiagnosticsReply {
        version: version.to_string(),
        log_path: log_path.display().to_string(),
        logs: read_log_tail(log_path),
        report: device_report(devices),
        report_error,
        autostart,
        readme_url: README_URL.to_string(),
        limitations_url: LIMITATIONS_URL.to_string(),
        releases_url: RELEASES_URL.to_string(),
    }
}

pub fn allowed_url(url: &str) -> bool {
    matches!(url, README_URL | LIMITATIONS_URL | RELEASES_URL)
}

#[cfg(windows)]
pub fn open_url(url: &str) -> Result<(), String> {
    if !allowed_url(url) {
        return Err("the URL is not an allowed project link".into());
    }
    std::process::Command::new("rundll32.exe")
        .arg("url.dll,FileProtocolHandler")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("cannot open the link: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use obsbot_proto::Description;

    fn device(serial: &str) -> Device {
        Device {
            id: format!("sn:{serial}"),
            name: format!("Camera {serial}"),
            model: "tiny2lite".into(),
            support: Support::Tested,
            serial: Some(serial.into()),
            firmware: Some("6.2.8.1".into()),
            video_node: Some("/dev/video0".into()),
            available: true,
            replaced_by: None,
            leased_by: None,
            usb: Usb {
                vendor: "3564".into(),
                product: "fef9".into(),
                product_name: Some("OBSBOT Tiny 2 Lite".into()),
                bcd_device: "0510".into(),
                path: "1-2".into(),
                serial_present: true,
                interfaces: vec!["0e".into()],
                extension_units: Vec::new(),
            },
            description: Description::default(),
        }
    }

    #[test]
    fn report_has_usb_facts_and_no_id_or_serial() {
        let text = device_report(&[device("SECRET-123")]);
        assert!(text.contains("\"model\": \"tiny2lite\""));
        assert!(text.contains("\"vendor\": \"3564\""));
        assert!(!text.contains("SECRET-123"));
        assert!(!text.contains("sn:"));
        assert!(!text.contains("\"serial\":"));
        assert!(!text.contains("\"name\":"));
    }

    #[test]
    fn log_appends_and_tails_the_last_lines() {
        let dir = std::env::temp_dir().join(format!(
            "obsbot4windows-diagnostics-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let path = log_path(&dir);
        append_log(&path, "first line");
        append_log(&path, "second line");
        let text = read_log_tail(&path);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with("first line"));
        assert!(lines[1].ends_with("second line"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_project_links_may_be_opened() {
        assert!(allowed_url(README_URL));
        assert!(allowed_url(LIMITATIONS_URL));
        assert!(allowed_url(RELEASES_URL));
        assert!(!allowed_url("https://example.com"));
        assert!(!allowed_url("file:///C:/Windows"));
    }

    #[test]
    fn reply_combines_version_log_report_and_links() {
        let dir = std::env::temp_dir().join(format!(
            "obsbot4windows-reply-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let path = log_path(&dir);
        append_log(&path, "started");
        let reply = diagnostics_reply(
            "1.5.0",
            &path,
            &[device("SECRET")],
            Some("daemon unavailable".into()),
            true,
        );
        assert_eq!(reply.version, "1.5.0");
        assert!(reply.logs.contains("started"));
        assert!(reply.report.contains("tiny2lite"));
        assert!(!reply.report.contains("SECRET"));
        assert_eq!(reply.report_error.as_deref(), Some("daemon unavailable"));
        assert!(reply.autostart);
        assert_eq!(reply.readme_url, README_URL);
        let _ = fs::remove_dir_all(&dir);
    }
}
