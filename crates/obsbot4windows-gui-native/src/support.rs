use crate::app_log::AppPaths;
use obsbot4windows_gui_core::model::State;
use obsbot4windows_gui_core::support::build_support_bundle;
use std::fs;
use std::path::{Path, PathBuf};

pub fn export_support_bundle(
    state: &State,
    paths: &AppPaths,
    created_at_ms: u64,
) -> Result<(PathBuf, usize), String> {
    let bytes = build_support_bundle(state, created_at_ms)?;
    let path = write_support_archive(&paths.support_dir(), &bytes, created_at_ms)?;
    Ok((path, bytes.len()))
}

pub fn write_support_archive(
    dir: &Path,
    bytes: &[u8],
    created_at_ms: u64,
) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|error| format!("cannot create support directory: {error}"))?;
    let path = dir.join(format!("obsbot4windows-support-{created_at_ms}.zip"));
    fs::write(&path, bytes).map_err(|error| format!("cannot write support bundle: {error}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn writes_support_archive_under_the_support_directory() {
        let root = std::env::temp_dir().join(format!(
            "obsbot-native-support-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let dir = root.join("support");
        let bytes = b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
        let path = write_support_archive(&dir, bytes, 1234).expect("support archive");
        assert!(path.ends_with("support/obsbot4windows-support-1234.zip"));
        assert_eq!(fs::read(&path).expect("archive bytes"), bytes);
        let _ = fs::remove_dir_all(&root);
    }
}
