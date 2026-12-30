use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 1_048_576;
const MAX_TAIL_LINES: usize = 200;

#[derive(Clone, Debug)]
pub struct AppPaths {
    root: PathBuf,
}

impl AppPaths {
    pub fn discover() -> Self {
        let root = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("dev.levosilimo.obsbot4windows");
        Self { root }
    }

    pub fn log_file(&self) -> PathBuf {
        self.root.join("logs").join("obsbot4windows-gui.log")
    }

    pub fn window_file(&self) -> PathBuf {
        self.root.join("window.json")
    }

    pub fn preferences_file(&self) -> PathBuf {
        self.root.join("preferences.json")
    }

    pub fn snapshots_dir(&self) -> PathBuf {
        self.root.join("snapshots")
    }

    pub fn thumbnails_dir(&self) -> PathBuf {
        self.root.join("thumbnails")
    }

    pub fn support_dir(&self) -> PathBuf {
        self.root.join("support")
    }

    pub fn updates_dir(&self) -> PathBuf {
        self.root.join("updates")
    }
}

pub fn wall_clock_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Clone, Debug)]
pub struct AppLog {
    path: PathBuf,
}

impl AppLog {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, message: &str) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::metadata(&self.path).is_ok_and(|meta| meta.len() > MAX_LOG_BYTES) {
            let rotated = self.path.with_extension("old.log");
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(&self.path, rotated);
        }
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let _ = writeln!(file, "{timestamp} {message}");
        }
    }

    pub fn tail(&self) -> String {
        let text = match fs::read(&self.path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(_) => return String::new(),
        };
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(MAX_TAIL_LINES);
        lines[start..].join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_appends_rotates_and_tails() {
        let dir = std::env::temp_dir().join(format!(
            "obsbot-native-log-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let path = dir.join("logs").join("obsbot4windows-gui.log");
        let log = AppLog::new(path);
        log.write("first line");
        log.write("second line");
        let tail = log.tail();
        let lines: Vec<&str> = tail.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with("first line"));
        assert!(lines[1].ends_with("second line"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paths_live_under_the_appdata_root() {
        let paths = AppPaths::discover();
        assert!(paths.log_file().ends_with("logs/obsbot4windows-gui.log"));
        assert!(paths.window_file().ends_with("window.json"));
        assert!(paths.preferences_file().ends_with("preferences.json"));
        assert!(paths.snapshots_dir().ends_with("snapshots"));
        assert!(paths.thumbnails_dir().ends_with("thumbnails"));
        assert!(paths.support_dir().ends_with("support"));
    }
}
