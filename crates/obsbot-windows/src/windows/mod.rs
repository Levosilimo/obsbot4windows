pub mod bus;
mod com;
mod controls;
mod ds;
pub mod enumerate;
mod ks;
pub mod lock;
mod mf;
pub mod on_air;
pub mod preview;

use crate::guid::XuGuid;
use crate::xu::Xu;
use obsbot_device::contract::CameraError;
use obsbot_device::contract::camera::Result;

pub type WindowsXu = Xu<ks::KsControl>;
pub use ks::KsControl;

pub fn open_media_foundation(symbolic_link: &str, xu_guid: XuGuid) -> Result<WindowsXu> {
    mf::open(symbolic_link, xu_guid)
}

pub fn open_directshow(symbolic_link: &str, xu_guid: XuGuid) -> Result<WindowsXu> {
    ds::open(symbolic_link, xu_guid)
}

pub fn open(symbolic_link: &str, xu_guid: XuGuid) -> Result<WindowsXu> {
    match open_media_foundation(symbolic_link, xu_guid) {
        Ok(transport) => Ok(transport),
        Err(media_foundation) => match open_directshow(symbolic_link, xu_guid) {
            Ok(transport) => Ok(transport),
            Err(directshow) => match media_foundation {
                CameraError::Gone => Err(CameraError::Gone),
                other => Err(CameraError::Io(format!(
                    "Media Foundation failed ({other}); DirectShow fallback failed ({directshow})"
                ))),
            },
        },
    }
}
