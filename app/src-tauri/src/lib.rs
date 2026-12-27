mod bridge;
#[cfg(windows)]
mod desktop;

pub use bridge::{
    BridgeError, BridgeEvent, CommandReply, DesktopBridge, StateReply, parse_fake_args,
    watch_endpoint, watch_hello,
};

#[cfg(windows)]
pub fn run() {
    desktop::run();
}
