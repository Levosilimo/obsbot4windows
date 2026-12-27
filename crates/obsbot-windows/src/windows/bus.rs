use crate::bus::{DeviceBackend, DeviceBus, ObservedDevice};
use crate::guid::XuGuid;
use crate::transport::{DeviceHost, DeviceTransport};
use crate::windows::enumerate;
use crate::windows::lock::NamedLock;
use crate::windows::on_air;
use obsbot_device::contract::camera::Result;
use obsbot_device::contract::{Camera, CameraError, ModelEntry, OnAir};
use obsbot_device::family::link::{Timing, process_sequence};
use obsbot_device::models::tiny2lite::model::Tiny2Lite;
use obsbot_proto::Usb;

pub struct WindowsHost {
    device: ObservedDevice,
    lock: NamedLock,
}

impl WindowsHost {
    fn new(device: ObservedDevice) -> Self {
        let lock = NamedLock::for_camera(&device.video_instance);
        Self { device, lock }
    }

    fn refresh(&self) -> Result<ObservedDevice> {
        enumerate::find_by_link(&self.device.symbolic_link).ok_or(CameraError::Gone)
    }
}

impl DeviceHost for WindowsHost {
    fn usb(&mut self) -> Result<Usb> {
        Ok(self.refresh()?.usb)
    }

    fn usb_serial(&mut self) -> Result<Option<String>> {
        enumerate::read_serial(&self.device)
    }

    fn video_name(&mut self) -> Result<Option<String>> {
        Ok(self.refresh()?.video_name)
    }

    fn on_air(&mut self) -> Result<OnAir> {
        if !enumerate::present(&self.device.video_instance) {
            return Err(CameraError::Gone);
        }
        on_air::query(&self.device.symbolic_link)
    }

    fn hold(&mut self) -> Result<()> {
        self.lock.hold()
    }

    fn release(&mut self) {
        self.lock.release();
    }
}

pub struct WindowsSource;

impl DeviceBackend for WindowsSource {
    fn devices(&self) -> Vec<ObservedDevice> {
        enumerate::scan()
    }

    fn open_camera(
        &self,
        device: &ObservedDevice,
        model: &'static ModelEntry,
    ) -> Result<Box<dyn Camera>> {
        if model.key != "tiny2lite" {
            return Err(CameraError::Io(format!(
                "no constructor for the model {}",
                model.key
            )));
        }
        let guid_text = model.xu_guid.unwrap_or_default();
        let guid = XuGuid::parse(guid_text)
            .map_err(|error| CameraError::Io(format!("extension-unit GUID: {error}")))?;
        if !device
            .usb
            .extension_units
            .iter()
            .any(|unit| unit.guid == guid_text)
        {
            return Err(CameraError::Io(format!(
                "no extension unit {guid_text} in the USB descriptor"
            )));
        }
        let xu = crate::windows::open(&device.symbolic_link, guid)?;
        let host = WindowsHost::new(device.clone());
        let transport = DeviceTransport::new(xu, Box::new(host));
        Ok(Box::new(Tiny2Lite::checked(
            transport,
            process_sequence(),
            Timing::CAMERA,
        )))
    }
}

pub type WindowsBus = DeviceBus<WindowsSource>;

pub fn windows_bus() -> WindowsBus {
    DeviceBus::new(WindowsSource)
}
