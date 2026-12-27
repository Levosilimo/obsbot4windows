mod bridge;
#[cfg(windows)]
mod desktop;

pub use bridge::{
    BridgeError, BridgeEvent, DesktopBridge, StateReply, parse_fake_args, watch_endpoint,
};

#[cfg(windows)]
pub fn run() {
    desktop::run();
}
