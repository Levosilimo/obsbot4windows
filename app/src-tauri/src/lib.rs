mod bridge;
#[cfg(windows)]
mod desktop;
#[cfg(any(windows, test))]
mod diagnostics;
#[cfg(windows)]
mod preview;
#[cfg(any(windows, test))]
mod tray_model;
#[cfg(windows)]
mod updater;
#[cfg(any(windows, test))]
mod window_fit;

pub use bridge::{
    BridgeError, BridgeEvent, CommandReply, DesktopBridge, StateReply, parse_fake_args,
    watch_endpoint, watch_hello,
};

#[cfg(windows)]
pub fn run() {
    desktop::run();
}
