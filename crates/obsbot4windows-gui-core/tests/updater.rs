use obsbot4windows_gui_core::a11y::build_tree;
use obsbot4windows_gui_core::layout::Layout;
use obsbot4windows_gui_core::model::{Effect, Hit, RectF, State};
use obsbot4windows_gui_core::painter::{Painter, TextAlign, TextStyle};
use obsbot4windows_gui_core::shell::tray_state;
use obsbot4windows_gui_core::theme::Color;
use obsbot4windows_gui_core::updater::{
    UPDATE_PUBLIC_KEY, UpdateManifest, is_newer_version, verify_update_signature,
};
use obsbot4windows_gui_core::view::View;
use obsbot4windows_gui_core::views::draw_views;
use serde_json::json;

const FIXTURE_VERSION: &str = "1.6.0";
const FIXTURE_KEY: &str = include_str!("fixtures/updater/test.key.pub");
const FIXTURE_SIGNATURE: &str = include_str!("fixtures/updater/fixture.bin.sig");
const FIXTURE_DATA: &[u8] = include_bytes!("fixtures/updater/fixture.bin");

struct MockPainter {
    labels: Vec<String>,
}

impl MockPainter {
    fn new() -> Self {
        Self { labels: Vec::new() }
    }
}

impl Painter for MockPainter {
    fn fill_round(&mut self, _rect: RectF, _radius: f32, _color: Color) {}
    fn stroke_round(&mut self, _rect: RectF, _radius: f32, _color: Color, _width: f32) {}
    fn circle(&mut self, _center: (f32, f32), _radius: f32, _color: Color) {}
    fn ring(&mut self, _center: (f32, f32), _radius: f32, _color: Color, _width: f32) {}
    fn line(&mut self, _from: (f32, f32), _to: (f32, f32), _color: Color, _width: f32) {}
    fn text(
        &mut self,
        _rect: RectF,
        value: &str,
        _style: TextStyle,
        _color: Color,
        _align: TextAlign,
    ) {
        self.labels.push(value.to_string());
    }
    fn measure_text(&mut self, value: &str, style: TextStyle) -> (f32, f32) {
        (
            value.chars().count() as f32 * style.size * 0.55,
            style.size * 1.4,
        )
    }
    fn preview_frame(&mut self, _pixels: &[u8], _size: (u32, u32), _seq: u64, _rect: RectF) {}
    fn push_clip(&mut self, _rect: RectF) {}
    fn pop_clip(&mut self) {}
}

fn manifest_json() -> serde_json::Value {
    json!({
        "version": FIXTURE_VERSION,
        "pub_date": "2026-12-28T00:00:00Z",
        "notes": "Native updater",
        "platforms": {
            "windows-x86_64": {
                "signature": FIXTURE_SIGNATURE.trim(),
                "url": "https://github.com/Levosilimo/obsbot4windows/releases/download/v1.6.0/obsbot4windows-1.6.0-windows-x86_64-setup.exe"
            }
        }
    })
}

fn manifest() -> UpdateManifest {
    UpdateManifest::from_value(&manifest_json()).unwrap()
}

#[test]
fn signature_fixture_verifies_and_rejects_tampering_and_wrong_version() {
    verify_update_signature(
        FIXTURE_KEY,
        FIXTURE_SIGNATURE,
        FIXTURE_VERSION,
        FIXTURE_DATA,
    )
    .expect("fixture signature verifies");
    let tampered = b"obsbot4windows updater fixture v2\n";
    assert!(
        verify_update_signature(FIXTURE_KEY, FIXTURE_SIGNATURE, FIXTURE_VERSION, tampered).is_err()
    );
    let wrong_version =
        verify_update_signature(FIXTURE_KEY, FIXTURE_SIGNATURE, "1.6.1", FIXTURE_DATA).unwrap_err();
    assert!(wrong_version.contains("bound to version 1.6.0"));
    assert!(
        verify_update_signature(
            UPDATE_PUBLIC_KEY,
            FIXTURE_SIGNATURE,
            FIXTURE_VERSION,
            FIXTURE_DATA
        )
        .is_err()
    );
    assert!(
        verify_update_signature(
            FIXTURE_KEY,
            "not-a-signature",
            FIXTURE_VERSION,
            FIXTURE_DATA
        )
        .is_err()
    );
}

#[test]
fn manifest_parse_requires_semver_signature_and_authorized_https_release_url() {
    let manifest = manifest();
    assert_eq!(manifest.version, "1.6.0");
    assert_eq!(manifest.notes.as_deref(), Some("Native updater"));
    let mut value = manifest_json();
    value["platforms"]["windows-x86_64"]["url"] =
        json!("http://github.com/Levosilimo/obsbot4windows/releases/x.exe");
    assert!(UpdateManifest::from_value(&value).is_err());
    let mut value = manifest_json();
    value["platforms"]["windows-x86_64"]["url"] = json!("https://evil.example/setup.exe");
    assert!(UpdateManifest::from_value(&value).is_err());
    let mut value = manifest_json();
    value["platforms"]["windows-x86_64"]["signature"] = json!("");
    assert!(UpdateManifest::from_value(&value).is_err());
    let mut value = manifest_json();
    value["version"] = json!("latest");
    assert!(UpdateManifest::from_value(&value).is_err());
    let mut value = manifest_json();
    value.as_object_mut().unwrap().remove("platforms");
    assert!(UpdateManifest::from_value(&value).is_err());
}

#[test]
fn semver_comparison_ignores_older_or_equal_versions() {
    assert!(is_newer_version("1.5.0", "1.6.0").unwrap());
    assert!(!is_newer_version("1.5.0", "1.5.0").unwrap());
    assert!(!is_newer_version("1.6.0", "1.5.9").unwrap());
    assert!(is_newer_version("1.5.0", "1.6.0-beta.1").unwrap());
    assert!(!is_newer_version("1.6.0", "1.6.0-beta.1").unwrap());
    assert!(is_newer_version("bad", "1.6.0").is_err());
}

fn state_from_legacy_version() -> State {
    let mut state = State::new(true);
    state.update.current_version = "1.5.0".into();
    state
}

#[test]
fn update_check_install_lifecycle_controls_hits_and_tray() {
    let mut state = state_from_legacy_version();
    assert_eq!(state.update.summary(), "not checked");
    assert!(state.update_check_disable_reason().is_none());
    assert!(state.update_install_disable_reason().is_some());

    let effects = state.activate_hit(Hit::UpdateCheck);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::CheckForUpdates))
    );
    assert!(state.update.busy());
    assert!(state.update_check_disable_reason().is_some());
    let busy_effects = state.activate_hit(Hit::UpdateCheck);
    assert!(
        !busy_effects
            .iter()
            .any(|effect| matches!(effect, Effect::CheckForUpdates))
    );
    assert!(state.error.is_some());
    state.error = None;

    state.apply_update_check_finished(Ok(Some(manifest())));
    assert_eq!(state.update.available_version(), Some("1.6.0"));
    assert_eq!(
        state.update.install_label().as_deref(),
        Some("Install update v1.6.0")
    );
    assert!(state.update_install_disable_reason().is_none());
    let tray = tray_state(&state);
    assert_eq!(tray.update_available.as_deref(), Some("1.6.0"));
    assert!(!tray.update_busy);

    state.a11y_hits = vec![
        (Hit::UpdateCheck, RectF::new(10.0, 10.0, 120.0, 28.0), false),
        (
            Hit::UpdateInstall,
            RectF::new(140.0, 10.0, 140.0, 28.0),
            false,
        ),
    ];
    let tree = build_tree(&state);
    let labels: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(str::to_string))
        .collect();
    assert!(labels.iter().any(|label| label == "Check for updates"));
    assert!(labels.iter().any(|label| label == "Install update v1.6.0"));

    let effects = state.activate_hit(Hit::UpdateInstall);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::InstallUpdate))
    );
    assert!(matches!(
        &state.update.status,
        obsbot4windows_gui_core::updater::UpdateStatus::Downloading { version, .. } if version == "1.6.0"
    ));
    assert!(tray_state(&state).update_busy);
    state.apply_update_progress(1024, Some(4096));
    assert!(state.update.summary().contains("25%"));
    state.update_verify_started("1.6.0");
    state.update_install_started("1.6.0");
    state.apply_update_installed("1.6.0");
    assert!(state.update.available_version().is_none());
    assert_eq!(state.update.summary(), "update 1.6.0 installed");
    assert!(state.update_install_disable_reason().is_some());
}

#[test]
fn update_errors_and_up_to_date_results_are_reported() {
    let mut state = state_from_legacy_version();
    state.apply_update_check_finished(Ok(None));
    assert_eq!(state.update.summary(), "up to date (1.5.0)");
    state.apply_update_check_finished(Ok(Some(manifest())));
    state.apply_update_failed("download failed");
    assert_eq!(state.update.summary(), "update failed: download failed");
    assert!(state.error.as_deref().unwrap().contains("download failed"));
    assert_eq!(state.update.available_version(), Some("1.6.0"));
    let effects = state.activate_hit(Hit::UpdateInstall);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::InstallUpdate))
    );
    state.apply_update_check_finished(Err("network down".into()));
    assert_eq!(state.update.summary(), "update failed: network down");
}

#[test]
fn diagnostics_renders_update_status_and_actions() {
    let mut state = state_from_legacy_version();
    state.apply_update_check_finished(Ok(Some(manifest())));
    let index = state
        .panels
        .iter()
        .position(|panel| panel.kind == obsbot4windows_gui_core::panels::PanelKind::Diagnostics)
        .expect("diagnostics panel");
    state.activate_hit(Hit::Nav(index));
    let mut painter = MockPainter::new();
    let layout = Layout::for_client(1180.0, 820.0);
    {
        let mut view = View::new(&mut painter, &mut state);
        draw_views(&mut view, &layout);
    }
    assert!(painter.labels.iter().any(|label| label == "Updates"));
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label.contains("update 1.6.0 available"))
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label == "Check for updates")
    );
    assert!(
        painter
            .labels
            .iter()
            .any(|label| label == "Install update v1.6.0")
    );
}
