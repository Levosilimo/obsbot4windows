use obsbot_device::contract::camera::Result;
use obsbot_device::contract::{ControlRange, OnAir, Transport};
use obsbot_proto::Usb;

pub trait DeviceHost: Send {
    fn usb(&mut self) -> Result<Usb>;
    fn usb_serial(&mut self) -> Result<Option<String>>;
    fn video_name(&mut self) -> Result<Option<String>>;
    fn on_air(&mut self) -> Result<OnAir>;
    fn hold(&mut self) -> Result<()>;
    fn release(&mut self);
}

pub struct DeviceTransport<T> {
    inner: T,
    host: Box<dyn DeviceHost>,
}

impl<T> DeviceTransport<T> {
    pub fn new(inner: T, host: Box<dyn DeviceHost>) -> Self {
        Self { inner, host }
    }
}

impl<T: Transport> Transport for DeviceTransport<T> {
    fn xu_len(&mut self, selector: u8) -> Result<u16> {
        self.inner.xu_len(selector)
    }

    fn xu_get(&mut self, selector: u8, buf: &mut [u8]) -> Result<()> {
        self.inner.xu_get(selector, buf)
    }

    fn xu_set(&mut self, selector: u8, data: &[u8]) -> Result<()> {
        self.inner.xu_set(selector, data)
    }

    fn ctrl_get(&mut self, id: u32) -> Result<i32> {
        self.inner.ctrl_get(id)
    }

    fn ctrl_set(&mut self, id: u32, value: i32) -> Result<()> {
        self.inner.ctrl_set(id, value)
    }

    fn ctrl_range(&mut self, id: u32) -> Result<Option<ControlRange>> {
        self.inner.ctrl_range(id)
    }

    fn usb(&mut self) -> Result<Usb> {
        self.host.usb()
    }

    fn usb_serial(&mut self) -> Result<Option<String>> {
        self.host.usb_serial()
    }

    fn video_name(&mut self) -> Result<Option<String>> {
        self.host.video_name()
    }

    fn on_air(&mut self) -> Result<OnAir> {
        self.host.on_air()
    }

    fn hold(&mut self) -> Result<()> {
        self.host.hold()
    }

    fn release(&mut self) {
        self.host.release();
    }
}
