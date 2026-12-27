#[cfg(windows)]
mod app;
#[cfg(windows)]
mod backend;
#[cfg(windows)]
mod painter;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod preview;

#[cfg(windows)]
pub use platform::run;

#[cfg(windows)]
pub fn run_app(
    light: bool,
    preview_enabled: bool,
    endpoint: std::path::PathBuf,
    fake: Option<Vec<String>>,
) {
    platform::run(light, preview_enabled, endpoint, fake);
}

#[cfg(not(windows))]
pub fn run_app(
    light: bool,
    preview_enabled: bool,
    endpoint: std::path::PathBuf,
    fake: Option<Vec<String>>,
) {
    let _ = (light, preview_enabled, endpoint, fake);
}
