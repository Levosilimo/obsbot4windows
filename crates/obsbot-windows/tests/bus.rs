use obsbot_device::contract::camera::Result;
use obsbot_device::contract::{
    Bus, Camera, CameraError, ControlRange, ModelEntry, OnAir, Transport,
};
use obsbot_device::registry::REGISTRY;
use obsbot_proto::Usb;
use obsbot_windows::bus::{DeviceBackend, DeviceBus, ObservedDevice, scan_devices};
use obsbot_windows::transport::{DeviceHost, DeviceTransport};
use obsbot_windows::usb::{configuration, hardware_id_parts, usb_facts};
use std::sync::{Arc, Mutex};

const CONFIG: &str = include_str!("fixtures/windows_bus_config.hex");

fn descriptor() -> Vec<u8> {
    hex::decode(CONFIG.trim()).expect("config descriptor fixture")
}

fn sample_usb(path: &str, product: &str) -> Usb {
    let mut usb = usb_facts(
        0x3564,
        0xfef9,
        Some("0510".into()),
        Some("OBSBOT Tiny 2 Lite".into()),
        path.into(),
        false,
        &descriptor(),
    );
    usb.product = product.into();
    usb
}

fn observed(path: &str, product: &str) -> ObservedDevice {
    ObservedDevice {
        video_instance: format!("USB\\VID_3564&PID_{product}&MI_00\\instance"),
        parent_instance: format!("USB\\VID_3564&PID_{product}\\parent"),
        hub_interface: "\\\\?\\usb#hub".into(),
        symbolic_link: format!(
            "\\\\?\\usb#vid_3564&pid_{product}#instance#{{e5323777-f976-4f5b-9b55-b94699c46e44}}\\global"
        ),
        video_name: Some("OBSBOT Tiny 2 Lite StreamCamera".into()),
        usb: sample_usb(path, product),
        devnum: 54,
        port: 3,
        serial_index: 0,
    }
}

struct FakeBackend {
    devices: Vec<ObservedDevice>,
    opened: Arc<Mutex<Vec<String>>>,
}

impl DeviceBackend for FakeBackend {
    fn devices(&self) -> Vec<ObservedDevice> {
        self.devices.clone()
    }

    fn open_camera(
        &self,
        device: &ObservedDevice,
        model: &'static ModelEntry,
    ) -> Result<Box<dyn Camera>> {
        self.opened
            .lock()
            .expect("opened list")
            .push(format!("{}:{}", model.key, device.usb.path));
        Err(CameraError::Io(format!("opened {}", device.usb.path)))
    }
}

#[test]
fn the_recorded_config_descriptor_yields_interfaces_and_the_extension_unit() {
    let facts = configuration(&descriptor());
    assert_eq!(facts.interfaces, ["0e", "0e", "01", "01"]);
    assert_eq!(facts.extension_units.len(), 1);
    let unit = &facts.extension_units[0];
    assert_eq!(unit.unit, 2);
    assert_eq!(unit.guid, "9a1e7291-6843-4683-6d92-39bc7906ee49");
    assert_eq!(unit.controls, 19);
}

#[test]
fn hardware_ids_split_into_vendor_product_and_revision() {
    assert_eq!(
        hardware_id_parts("USB\\VID_3564&PID_FEF9&REV_0510"),
        Some((0x3564, 0xfef9, Some("0510".into())))
    );
    assert_eq!(
        hardware_id_parts("USB\\VID_3564&PID_FEF9&MI_00"),
        Some((0x3564, 0xfef9, None))
    );
    assert_eq!(hardware_id_parts("not a hardware id"), None);
}

#[test]
fn usb_facts_carry_descriptor_interfaces_and_units() {
    let usb = usb_facts(
        0x3564,
        0xfef9,
        Some("0510".into()),
        Some("OBSBOT Tiny 2 Lite".into()),
        "7&abc&0&3".into(),
        false,
        &descriptor(),
    );
    assert_eq!(usb.vendor, "3564");
    assert_eq!(usb.product, "fef9");
    assert_eq!(usb.bcd_device, "0510");
    assert_eq!(usb.path, "7&abc&0&3");
    assert!(!usb.serial_present);
    assert_eq!(usb.interfaces, ["0e", "0e", "01", "01"]);
    assert_eq!(usb.extension_units.len(), 1);
}

#[test]
fn scan_maps_supported_and_unsupported_devices_and_sorts_by_path() {
    let devices = vec![observed("7&b&0&3", "fef9"), observed("7&a&0&3", "fa02")];
    let found = scan_devices(devices, &REGISTRY);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].usb.path, "7&a&0&3");
    assert!(found[0].model.is_none());
    assert_eq!(found[1].usb.path, "7&b&0&3");
    assert_eq!(found[1].model.map(|model| model.key), Some("tiny2lite"));
    assert_eq!(found[1].devnum, 54);
    assert!(found[1].video_node.as_deref().unwrap().contains("pid_fef9"));
}

#[test]
fn scan_keeps_devnum_changes_for_the_same_usb_path_after_a_replug() {
    let mut replugged = observed("7&b&0&3", "fef9");
    replugged.devnum = 55;
    let found = scan_devices(vec![observed("7&b&0&3", "fef9"), replugged], &REGISTRY);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].devnum, 54);
    assert_eq!(found[1].devnum, 55);
    assert_eq!(found[0].usb.path, found[1].usb.path);
}

#[test]
fn scan_drops_devices_of_unlisted_vendors() {
    let mut device = observed("7&c&0&3", "fef9");
    device.usb.vendor = "1234".into();
    assert!(scan_devices(vec![device], &REGISTRY).is_empty());
}

#[test]
fn device_bus_open_rechecks_the_link_and_calls_the_backend() {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let backend = FakeBackend {
        devices: vec![observed("7&b&0&3", "fef9")],
        opened: Arc::clone(&opened),
    };
    let bus = DeviceBus::new(backend);
    let found = bus.scan().into_iter().next().expect("one camera");
    let error = bus.open(&found).err().expect("fake open fails");
    assert!(error.to_string().contains("opened 7&b&0&3"));
    assert_eq!(*opened.lock().unwrap(), ["tiny2lite:7&b&0&3"]);
    let mut missing = found;
    missing.video_node = Some("\\\\?\\usb#missing".into());
    assert!(matches!(bus.open(&missing), Err(CameraError::Gone)));
}

#[test]
fn device_bus_open_refuses_an_unsupported_device_without_asking_the_backend() {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let backend = FakeBackend {
        devices: vec![observed("7&a&0&3", "fa02")],
        opened: Arc::clone(&opened),
    };
    let bus = DeviceBus::new(backend);
    let found = bus.scan().into_iter().next().expect("unsupported device");
    match bus.open(&found) {
        Err(CameraError::Io(message)) => assert!(message.contains("unsupported")),
        Err(other) => panic!("unexpected error {other}"),
        Ok(_) => panic!("unsupported device opened"),
    }
    assert!(opened.lock().unwrap().is_empty());
}

struct FakeTransport;

impl Transport for FakeTransport {
    fn xu_len(&mut self, _selector: u8) -> Result<u16> {
        Ok(60)
    }

    fn xu_get(&mut self, _selector: u8, buf: &mut [u8]) -> Result<()> {
        buf.fill(7);
        Ok(())
    }

    fn xu_set(&mut self, _selector: u8, _data: &[u8]) -> Result<()> {
        Ok(())
    }

    fn ctrl_get(&mut self, _id: u32) -> Result<i32> {
        Ok(12)
    }

    fn ctrl_set(&mut self, _id: u32, _value: i32) -> Result<()> {
        Ok(())
    }

    fn ctrl_range(&mut self, _id: u32) -> Result<Option<ControlRange>> {
        Ok(None)
    }

    fn usb(&mut self) -> Result<Usb> {
        Err(CameraError::Io("inner usb".into()))
    }

    fn usb_serial(&mut self) -> Result<Option<String>> {
        Ok(None)
    }

    fn video_name(&mut self) -> Result<Option<String>> {
        Ok(None)
    }

    fn on_air(&mut self) -> Result<OnAir> {
        Ok(OnAir::default())
    }
}

struct FakeHost {
    usb: Usb,
    calls: Arc<Mutex<Vec<String>>>,
}

impl DeviceHost for FakeHost {
    fn usb(&mut self) -> Result<Usb> {
        self.calls.lock().unwrap().push("usb".into());
        Ok(self.usb.clone())
    }

    fn usb_serial(&mut self) -> Result<Option<String>> {
        self.calls.lock().unwrap().push("serial".into());
        Ok(Some("SN12345678".into()))
    }

    fn video_name(&mut self) -> Result<Option<String>> {
        self.calls.lock().unwrap().push("video".into());
        Ok(Some("OBSBOT Tiny 2 Lite StreamCamera".into()))
    }

    fn on_air(&mut self) -> Result<OnAir> {
        self.calls.lock().unwrap().push("on_air".into());
        Ok(OnAir {
            active: false,
            apps: vec!["FakeApp".into()],
        })
    }

    fn hold(&mut self) -> Result<()> {
        self.calls.lock().unwrap().push("hold".into());
        Ok(())
    }

    fn release(&mut self) {
        self.calls.lock().unwrap().push("release".into());
    }
}

#[test]
fn device_transport_delegates_extension_calls_and_host_operations() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let host = FakeHost {
        usb: sample_usb("7&b&0&3", "fef9"),
        calls: Arc::clone(&calls),
    };
    let mut transport = DeviceTransport::new(FakeTransport, Box::new(host));
    let mut buffer = [0u8; 4];
    assert_eq!(transport.xu_len(6), Ok(60));
    assert_eq!(transport.xu_get(6, &mut buffer), Ok(()));
    assert_eq!(buffer, [7; 4]);
    assert_eq!(transport.ctrl_get(0x0098_0900), Ok(12));
    assert_eq!(transport.usb().map(|usb| usb.product), Ok("fef9".into()));
    assert_eq!(transport.usb_serial(), Ok(Some("SN12345678".into())));
    assert_eq!(
        transport.video_name(),
        Ok(Some("OBSBOT Tiny 2 Lite StreamCamera".into()))
    );
    assert_eq!(
        transport.on_air().map(|air| air.apps),
        Ok(vec!["FakeApp".into()])
    );
    assert_eq!(transport.hold(), Ok(()));
    transport.release();
    assert_eq!(
        *calls.lock().unwrap(),
        ["usb", "serial", "video", "on_air", "hold", "release"]
    );
}
