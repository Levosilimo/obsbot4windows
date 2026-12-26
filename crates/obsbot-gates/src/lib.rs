use std::path::{Path, PathBuf};

pub const OWNED_CRATE_PREFIXES: &[&str] = &["obsbot-gates", "obsbot-windows", "obsbot4windows"];

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the gates crate lives under crates/ in the workspace")
        .to_path_buf()
}

pub fn owned_crates(root: &Path) -> Vec<PathBuf> {
    let crates = root.join("crates");
    let Ok(entries) = std::fs::read_dir(&crates) else {
        return Vec::new();
    };
    let mut owned: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            OWNED_CRATE_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix))
        })
        .collect();
    owned.sort();
    owned
}

pub fn rust_sources(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

pub fn owned_sources(root: &Path) -> Vec<PathBuf> {
    let mut sources = Vec::new();
    for krate in owned_crates(root) {
        for directory in ["src", "tests", "examples"] {
            sources.extend(rust_sources(&krate.join(directory)));
        }
    }
    sources.sort();
    sources
}
