#[cfg(windows)]
mod app;
#[cfg(windows)]
mod painter;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod preview;

#[cfg(windows)]
pub use platform::run;

#[cfg(not(windows))]
pub fn run(light: bool, preview_enabled: bool) {
    let _ = (light, preview_enabled);
}
