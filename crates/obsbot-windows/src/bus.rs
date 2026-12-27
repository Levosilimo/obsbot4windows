use obsbot_device::contract::camera::Result;
use obsbot_device::contract::{
    Bus, Camera, CameraError, Found, Lookup, ModelEntry, Registry, UsbId,
};
use obsbot_device::registry::REGISTRY;
use obsbot_proto::Usb;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedDevice {
    pub video_instance: String,
    pub parent_instance: String,
    pub hub_interface: String,
    pub symbolic_link: String,
    pub video_name: Option<String>,
    pub usb: Usb,
    pub devnum: u32,
    pub port: u32,
    pub serial_index: u8,
}

pub fn scan_devices(devices: Vec<ObservedDevice>, registry: &Registry) -> Vec<Found> {
    let mut found: Vec<Found> = devices
        .into_iter()
        .filter_map(|device| {
            let id = UsbId::from_usb(&device.usb)?;
            let model = match registry.lookup(id) {
                Lookup::NotListed => return None,
                Lookup::Unsupported => None,
                Lookup::Model(entry) => Some(entry),
            };
            Some(Found {
                usb: device.usb,
                devnum: device.devnum,
                video_node: Some(device.symbolic_link),
                model,
            })
        })
        .collect();
    found.sort_by(|left, right| left.usb.path.cmp(&right.usb.path));
    found
}

pub trait DeviceBackend: Send + Sync {
    fn devices(&self) -> Vec<ObservedDevice>;
    fn open_camera(
        &self,
        device: &ObservedDevice,
        model: &'static ModelEntry,
    ) -> Result<Box<dyn Camera>>;
}

pub struct DeviceBus<B: DeviceBackend> {
    backend: B,
}

impl<B: DeviceBackend> DeviceBus<B> {
    pub fn new(backend: B) -> Self {
        Self { backend }
    }
}

impl<B: DeviceBackend> Bus for DeviceBus<B> {
    fn scan(&self) -> Vec<Found> {
        scan_devices(self.backend.devices(), &REGISTRY)
    }

    fn open(&self, found: &Found) -> Result<Box<dyn Camera>> {
        let model = found
            .model
            .ok_or_else(|| CameraError::Io("an unsupported device is never opened".into()))?;
        let link = found
            .video_node
            .as_deref()
            .ok_or_else(|| CameraError::Io("the device has no video interface".into()))?;
        let device = self
            .backend
            .devices()
            .into_iter()
            .find(|device| device.symbolic_link.eq_ignore_ascii_case(link))
            .ok_or(CameraError::Gone)?;
        self.backend.open_camera(&device, model)
    }
}
