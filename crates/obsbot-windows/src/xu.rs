use crate::controls::StandardControls;
use crate::error::KsError;
use crate::guid::XuGuid;
use obsbot_device::contract::camera::Result;
use obsbot_device::contract::{CameraError, Transport};
use obsbot_device::contract::{ControlRange, OnAir};
use obsbot_proto::Usb;

pub const KS_GET: u32 = 1;
pub const KS_SET: u32 = 2;
pub const KS_TOPOLOGY: u32 = 0x1000_0000;
pub const TINY2LITE_XU_GUID: XuGuid = XuGuid::from_u128(0x9a1e_7291_6843_4683_6d92_39bc_7906_ee49);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KsRequest {
    pub property_set: XuGuid,
    pub selector: u8,
    pub flags: u32,
    pub node_id: u32,
}

pub trait KsChannel {
    fn property(
        &mut self,
        request: KsRequest,
        data: &mut [u8],
    ) -> std::result::Result<u32, KsError>;
}

pub struct Xu<C> {
    channel: C,
    property_set: XuGuid,
    node_id: u32,
    controls: Option<Box<dyn StandardControls + Send>>,
}

impl<C> Xu<C> {
    pub fn new(channel: C, property_set: XuGuid, node_id: u32) -> Self {
        Self {
            channel,
            property_set,
            node_id,
            controls: None,
        }
    }

    pub fn with_controls(mut self, controls: Box<dyn StandardControls + Send>) -> Self {
        self.controls = Some(controls);
        self
    }

    pub fn standard_controls_mut(
        &mut self,
    ) -> Option<&mut (dyn StandardControls + Send + 'static)> {
        match self.controls.as_mut() {
            Some(controls) => Some(&mut **controls),
            None => None,
        }
    }

    pub fn property_set(&self) -> XuGuid {
        self.property_set
    }

    pub fn node_id(&self) -> u32 {
        self.node_id
    }

    pub fn channel(&self) -> &C {
        &self.channel
    }

    pub fn channel_mut(&mut self) -> &mut C {
        &mut self.channel
    }

    fn request(&self, selector: u8, flags: u32) -> KsRequest {
        KsRequest {
            property_set: self.property_set,
            selector,
            flags: flags | KS_TOPOLOGY,
            node_id: self.node_id,
        }
    }
}

impl<C: KsChannel> Xu<C> {
    pub fn len(&mut self, selector: u8) -> Result<u16> {
        let request = self.request(selector, KS_GET);
        let mut empty = [0u8; 0];
        match self.channel.property(request, &mut empty) {
            Ok(returned) => length_from(selector, returned),
            Err(KsError::MoreData(length)) => length_from(selector, length),
            Err(error) => Err(error.into_camera(&format!("selector {selector:#04x} GET_LEN"))),
        }
    }

    pub fn get(&mut self, selector: u8, buf: &mut [u8]) -> Result<()> {
        let length = usize::from(self.len(selector)?);
        if buf.len() != length {
            return Err(CameraError::Io(format!(
                "selector {selector:#04x} is {length} bytes, not {}",
                buf.len()
            )));
        }
        let request = self.request(selector, KS_GET);
        match self.channel.property(request, buf) {
            Ok(returned) if returned as usize == buf.len() => Ok(()),
            Ok(returned) => Err(CameraError::Io(format!(
                "selector {selector:#04x} GET_CUR returned {returned} bytes, expected {}",
                buf.len()
            ))),
            Err(KsError::MoreData(returned)) => Err(CameraError::Io(format!(
                "selector {selector:#04x} GET_CUR returned {returned} bytes for a {length}-byte buffer"
            ))),
            Err(error) => Err(error.into_camera(&format!("selector {selector:#04x} GET_CUR"))),
        }
    }

    pub fn set(&mut self, selector: u8, data: &[u8]) -> Result<()> {
        let length = usize::from(self.len(selector)?);
        if data.len() > length {
            return Err(CameraError::Io(format!(
                "{} bytes for selector {selector:#04x}, which takes {length}",
                data.len()
            )));
        }
        let mut padded = vec![0u8; length];
        padded[..data.len()].copy_from_slice(data);
        let request = self.request(selector, KS_SET);
        match self.channel.property(request, &mut padded) {
            Ok(_) => Ok(()),
            Err(KsError::MoreData(returned)) => Err(CameraError::Io(format!(
                "selector {selector:#04x} SET_CUR returned {returned} bytes for a {length}-byte buffer"
            ))),
            Err(error) => Err(error.into_camera(&format!("selector {selector:#04x} SET_CUR"))),
        }
    }
}

fn length_from(selector: u8, length: u32) -> Result<u16> {
    if length == 0 {
        return Err(CameraError::Io(format!(
            "selector {selector:#04x} GET_LEN returned no length"
        )));
    }
    u16::try_from(length).map_err(|_| {
        CameraError::Io(format!(
            "selector {selector:#04x} GET_LEN returned {length} bytes, too large for a UVC selector"
        ))
    })
}

impl<C: KsChannel + Send> Transport for Xu<C> {
    fn xu_len(&mut self, selector: u8) -> Result<u16> {
        self.len(selector)
    }

    fn xu_get(&mut self, selector: u8, buf: &mut [u8]) -> Result<()> {
        self.get(selector, buf)
    }

    fn xu_set(&mut self, selector: u8, data: &[u8]) -> Result<()> {
        self.set(selector, data)
    }

    fn ctrl_get(&mut self, id: u32) -> Result<i32> {
        self.ctrl_get_mapped(id)
    }

    fn ctrl_set(&mut self, id: u32, value: i32) -> Result<()> {
        self.ctrl_set_mapped(id, value)
    }

    fn ctrl_range(&mut self, id: u32) -> Result<Option<ControlRange>> {
        self.ctrl_range_mapped(id)
    }

    fn usb(&mut self) -> Result<Usb> {
        Err(CameraError::Io(
            "USB facts are not read by the extension-unit transport".into(),
        ))
    }

    fn usb_serial(&mut self) -> Result<Option<String>> {
        Err(CameraError::Io(
            "the USB serial is not read by the extension-unit transport".into(),
        ))
    }

    fn video_name(&mut self) -> Result<Option<String>> {
        Err(CameraError::Io(
            "the video interface name is not read by the extension-unit transport".into(),
        ))
    }

    fn on_air(&mut self) -> Result<OnAir> {
        Err(CameraError::Io(
            "the on-air probe is not implemented by the extension-unit transport".into(),
        ))
    }
}
