use obsbot_gates::{owned_sources, rust_sources, workspace_root};
use std::fs;

#[test]
fn every_owned_source_file_is_in_the_module_map() {
    let root = workspace_root();
    let agents = fs::read_to_string(root.join("AGENTS.md")).expect("AGENTS.md");
    let mut missing = Vec::new();
    for path in owned_sources(&root) {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string()
            .replace('\\', "/");
        if !agents.contains(&relative) {
            missing.push(relative);
        }
    }
    missing.sort();
    assert!(
        missing.is_empty(),
        "AGENTS.md does not map these port-owned modules: {missing:?}"
    );
}

#[test]
fn the_plan_and_decisions_are_present() {
    let root = workspace_root();
    for name in ["PLAN.md", "AGENTS.md", "docs/decisions.md"] {
        let path = root.join(name);
        assert!(path.is_file(), "missing {}", path.display());
    }
}

#[test]
fn portable_gui_core_crates_stay_free_of_windows_and_direct2d_types() {
    let root = workspace_root();
    for krate in ["obsbot4windows-gui-core", "obsbot4windows-gui-bridge"] {
        let crate_dir = root.join("crates").join(krate);
        let manifest = fs::read_to_string(crate_dir.join("Cargo.toml")).expect("manifest");
        for line in manifest.lines() {
            let line = line.trim_start();
            assert!(
                !line.starts_with("windows =") && !line.starts_with("obsbot-windows"),
                "{krate} must stay platform-neutral: {line}"
            );
        }
        for source in rust_sources(&crate_dir.join("src")) {
            let text = fs::read_to_string(&source).expect("source");
            for forbidden in [
                "windows::",
                "windows_sys::",
                "ID2D1",
                "IDWrite",
                "HWND",
                "Direct2D",
                "accesskit_windows",
            ] {
                assert!(
                    !text.contains(forbidden),
                    "{krate} source {} leaks {forbidden}",
                    source.display()
                );
            }
        }
    }
}

#[test]
fn the_issue_template_has_the_state_contract() {
    let root = workspace_root();
    let template = fs::read_to_string(root.join(".github/ISSUE_TEMPLATE/port-task.md"))
        .expect("issue template");
    assert!(template.contains("Done when:"));
    assert!(template.contains("blocked-by:"));
}
