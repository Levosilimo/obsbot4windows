mod sync;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod app_log;
#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod backend;
#[cfg(windows)]
mod desktop_info;
#[cfg(windows)]
mod ime;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod painter;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod preview;
#[cfg(windows)]
mod support;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod updater;
#[cfg(windows)]
mod window_state;

#[cfg(windows)]
pub use platform::run;

#[cfg(windows)]
pub fn run_app(
    light: Option<bool>,
    preview_enabled: bool,
    endpoint: std::path::PathBuf,
    fake: Option<Vec<String>>,
    minimized: bool,
) {
    platform::run(light, preview_enabled, endpoint, fake, minimized);
}

#[cfg(not(windows))]
pub fn run_app(
    light: Option<bool>,
    preview_enabled: bool,
    endpoint: std::path::PathBuf,
    fake: Option<Vec<String>>,
    minimized: bool,
) {
    let _ = (light, preview_enabled, endpoint, fake, minimized);
}
