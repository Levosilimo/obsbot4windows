use crate::bus::ObservedDevice;
use crate::hresult::{classify_hresult, open_error};
use crate::usb::{hardware_id_parts, usb_facts};
use obsbot_device::contract::CameraError;
use obsbot_device::contract::camera::Result;
use obsbot_device::registry::REGISTRY;
use std::collections::HashMap;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_DEVNODE_STATUS_FLAGS, CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_DevNode_Status,
    CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW, CM_LOCATE_DEVNODE_NORMAL,
    CM_Locate_DevNodeW, CM_PROB, CR_SUCCESS, DIGCF_ALLCLASSES, DIGCF_PRESENT, DN_STARTED, HDEVINFO,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceInstanceIdW, SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_Address, DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_HardwareIds,
    DEVPKEY_Device_Parent, DEVPROP_TYPE_STRING, DEVPROP_TYPE_STRING_LIST, DEVPROP_TYPE_UINT32,
    DEVPROPTYPE,
};
use windows::Win32::Devices::Usb::{
    GUID_DEVINTERFACE_USB_HUB, IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION,
    IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX, USB_NODE_CONNECTION_INFORMATION_EX,
};
use windows::Win32::Foundation::{CloseHandle, DEVPROPKEY, HANDLE};
use windows::Win32::Media::KernelStreaming::KSCATEGORY_VIDEO_CAMERA;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::{GUID, PCWSTR};

struct SetupSet(HDEVINFO);

impl Drop for SetupSet {
    fn drop(&mut self) {
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

struct RawDevice {
    id: String,
    parent: Option<String>,
    hardware_ids: Vec<String>,
    bus_reported: Option<String>,
    address: Option<u32>,
}

struct HubPort {
    address: u16,
    serial_index: u8,
    vendor: u16,
    product: u16,
    bcd_device: u16,
}

struct HubHandle(HANDLE);

impl Drop for HubHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn decode_utf16(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[low, high]| u16::from_le_bytes([low, high]))
        .collect()
}

fn string_value(bytes: &[u8]) -> String {
    let units = decode_utf16(bytes);
    let end = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

fn list_value(bytes: &[u8]) -> Vec<String> {
    let units = decode_utf16(bytes);
    let mut values = Vec::new();
    let mut start = 0usize;
    for (index, unit) in units.iter().enumerate() {
        if *unit != 0 {
            continue;
        }
        if index == start {
            break;
        }
        values.push(String::from_utf16_lossy(&units[start..index]));
        start = index + 1;
    }
    values
}

fn u32_value(bytes: &[u8]) -> Option<u32> {
    let raw = bytes.get(..4)?;
    Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn instance_id(
    set: HDEVINFO,
    info: &windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA,
) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut required = 0u32;
    unsafe { SetupDiGetDeviceInstanceIdW(set, info, Some(&mut buffer), Some(&mut required)) }
        .ok()?;
    let units = &buffer[..buffer.len()];
    let end = units.iter().position(|unit| *unit == 0)?;
    Some(String::from_utf16_lossy(&units[..end]))
}

fn property(
    set: HDEVINFO,
    info: &windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
) -> Option<(DEVPROPTYPE, Vec<u8>)> {
    let mut kind = DEVPROPTYPE::default();
    let mut buffer = vec![0u8; 8192];
    let mut required = 0u32;
    unsafe {
        SetupDiGetDevicePropertyW(
            set,
            info,
            key as *const DEVPROPKEY,
            &mut kind,
            Some(&mut buffer),
            Some(&mut required),
            0,
        )
    }
    .ok()?;
    buffer.truncate(required as usize);
    Some((kind, buffer))
}

fn parent_of(
    set: HDEVINFO,
    info: &windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA,
) -> Option<String> {
    property(set, info, &DEVPKEY_Device_Parent)
        .and_then(|(kind, bytes)| (kind == DEVPROP_TYPE_STRING).then(|| string_value(&bytes)))
}

fn hardware_ids_of(
    set: HDEVINFO,
    info: &windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA,
) -> Vec<String> {
    property(set, info, &DEVPKEY_Device_HardwareIds)
        .map(|(kind, bytes)| {
            if kind == DEVPROP_TYPE_STRING_LIST {
                list_value(&bytes)
            } else if kind == DEVPROP_TYPE_STRING {
                vec![string_value(&bytes)]
            } else {
                Vec::new()
            }
        })
        .unwrap_or_default()
}

fn bus_reported_of(
    set: HDEVINFO,
    info: &windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA,
) -> Option<String> {
    property(set, info, &DEVPKEY_Device_BusReportedDeviceDesc)
        .and_then(|(kind, bytes)| (kind == DEVPROP_TYPE_STRING).then(|| string_value(&bytes)))
}

fn address_of(
    set: HDEVINFO,
    info: &windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA,
) -> Option<u32> {
    property(set, info, &DEVPKEY_Device_Address).and_then(|(kind, bytes)| {
        (kind == DEVPROP_TYPE_UINT32)
            .then(|| u32_value(&bytes))
            .flatten()
    })
}

fn collect_usb() -> Vec<RawDevice> {
    let enumerator = wide("USB");
    let Ok(set) = (unsafe {
        SetupDiGetClassDevsW(
            None,
            PCWSTR::from_raw(enumerator.as_ptr()),
            None,
            DIGCF_ALLCLASSES | DIGCF_PRESENT,
        )
    }) else {
        return Vec::new();
    };
    let set = SetupSet(set);
    let mut devices = Vec::new();
    let mut index = 0u32;
    loop {
        let mut info = windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA {
            cbSize: std::mem::size_of::<
                windows::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA,
            >() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut info) }.is_err() {
            break;
        }
        index += 1;
        let Some(id) = instance_id(set.0, &info) else {
            continue;
        };
        devices.push(RawDevice {
            id,
            parent: parent_of(set.0, &info),
            hardware_ids: hardware_ids_of(set.0, &info),
            bus_reported: bus_reported_of(set.0, &info),
            address: address_of(set.0, &info),
        });
    }
    devices
}

fn device_interfaces(class: &GUID, instance: &str) -> Vec<String> {
    let instance_wide = wide(instance);
    let mut size = 0u32;
    let status = unsafe {
        CM_Get_Device_Interface_List_SizeW(
            &mut size,
            class,
            PCWSTR::from_raw(instance_wide.as_ptr()),
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    if status != CR_SUCCESS || size == 0 {
        return Vec::new();
    }
    let mut buffer = vec![0u16; size as usize];
    let status = unsafe {
        CM_Get_Device_Interface_ListW(
            class,
            PCWSTR::from_raw(instance_wide.as_ptr()),
            &mut buffer,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    if status != CR_SUCCESS {
        return Vec::new();
    }
    let mut values = Vec::new();
    let mut start = 0usize;
    for (index, unit) in buffer.iter().enumerate() {
        if *unit != 0 {
            continue;
        }
        if index == start {
            break;
        }
        values.push(String::from_utf16_lossy(&buffer[start..index]));
        start = index + 1;
    }
    values
}

fn open_hub(path: &str) -> Result<HubHandle> {
    let name = wide(path);
    let handle = unsafe {
        CreateFileW(
            PCWSTR::from_raw(name.as_ptr()),
            0x8000_0000 | 0x4000_0000,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(|error| open_error(error.code().0, &error.message()).into_camera("USB hub"))?;
    Ok(HubHandle(handle))
}

fn port_info(hub: HANDLE, port: u32) -> Result<HubPort> {
    let connection = USB_NODE_CONNECTION_INFORMATION_EX {
        ConnectionIndex: port,
        ..Default::default()
    };
    let mut output = vec![0u8; 4096];
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            hub,
            IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX,
            Some((&connection as *const USB_NODE_CONNECTION_INFORMATION_EX).cast()),
            std::mem::size_of::<USB_NODE_CONNECTION_INFORMATION_EX>() as u32,
            Some(output.as_mut_ptr().cast()),
            output.len() as u32,
            Some(&mut returned),
            None,
        )
    }
    .map_err(|error| {
        classify_hresult(error.code().0, &error.message(), returned)
            .into_camera("USB port information")
    })?;
    let bytes = &output[..(returned as usize).min(output.len())];
    if bytes.len() < 27 {
        return Err(CameraError::Io("USB port information was too short".into()));
    }
    Ok(HubPort {
        address: u16::from_le_bytes([bytes[25], bytes[26]]),
        serial_index: bytes[20],
        vendor: u16::from_le_bytes([bytes[12], bytes[13]]),
        product: u16::from_le_bytes([bytes[14], bytes[15]]),
        bcd_device: u16::from_le_bytes([bytes[16], bytes[17]]),
    })
}

fn descriptor_bytes(hub: HANDLE, port: u32, setup: [u8; 8]) -> Result<Vec<u8>> {
    const HEADER: usize = 12;
    const DATA: usize = 4096;
    let mut buffer = vec![0u8; HEADER + DATA];
    buffer[0..4].copy_from_slice(&port.to_le_bytes());
    buffer[4..12].copy_from_slice(&setup);
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            hub,
            IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION,
            Some(buffer.as_ptr().cast()),
            buffer.len() as u32,
            Some(buffer.as_mut_ptr().cast()),
            buffer.len() as u32,
            Some(&mut returned),
            None,
        )
    }
    .map_err(|error| {
        classify_hresult(error.code().0, &error.message(), returned).into_camera("USB descriptor")
    })?;
    let total = (returned as usize).min(buffer.len());
    if total <= HEADER {
        return Err(CameraError::Io("USB descriptor returned no data".into()));
    }
    Ok(buffer[HEADER..total].to_vec())
}

fn configuration_descriptor(hub: HANDLE, port: u32) -> Result<Vec<u8>> {
    let setup = [0x80, 0x06, 0x00, 0x02, 0x00, 0x00, 0xff, 0x01];
    descriptor_bytes(hub, port, setup)
}

fn string_descriptor(hub: HANDLE, port: u32, index: u8) -> Result<Option<String>> {
    let setup = [0x80, 0x06, index, 0x03, 0x09, 0x04, 0xff, 0x00];
    let bytes = descriptor_bytes(hub, port, setup)?;
    if bytes.len() < 4 || bytes[1] != 0x03 {
        return Ok(None);
    }
    let units = decode_utf16(&bytes[2..]);
    let end = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    Ok(Some(String::from_utf16_lossy(&units[..end])))
}

pub fn scan() -> Vec<ObservedDevice> {
    let raw = collect_usb();
    let by_id: HashMap<String, &RawDevice> = raw
        .iter()
        .map(|device| (device.id.to_ascii_lowercase(), device))
        .collect();
    let mut observed = Vec::new();
    for camera in &raw {
        let lower = camera.id.to_ascii_lowercase();
        if !lower.contains("&mi_00\\") {
            continue;
        }
        let links = device_interfaces(&KSCATEGORY_VIDEO_CAMERA, &camera.id);
        let Some(symbolic_link) = links.into_iter().next() else {
            continue;
        };
        let parent = camera
            .parent
            .as_ref()
            .and_then(|id| by_id.get(&id.to_ascii_lowercase()).copied())
            .filter(|device| !device.id.to_ascii_lowercase().contains("&mi_"))
            .unwrap_or(camera);
        let Some((vendor, _product, _revision)) = parent
            .hardware_ids
            .iter()
            .find_map(|id| hardware_id_parts(id))
        else {
            continue;
        };
        if !REGISTRY.vendors.contains(&vendor) {
            continue;
        }
        let Some(hub_instance) = parent.parent.as_deref() else {
            continue;
        };
        let hub_paths = device_interfaces(
            &GUID_DEVINTERFACE_USB_HUB,
            by_id
                .get(&hub_instance.to_ascii_lowercase())
                .map(|hub| hub.id.as_str())
                .unwrap_or(hub_instance),
        );
        let Some(hub_path) = hub_paths.into_iter().next() else {
            continue;
        };
        let Some(address) = parent.address.or(camera.address) else {
            continue;
        };
        let Ok(hub) = open_hub(&hub_path) else {
            continue;
        };
        let Ok(port) = port_info(hub.0, address) else {
            continue;
        };
        let Ok(descriptor) = configuration_descriptor(hub.0, address) else {
            continue;
        };
        drop(hub);
        let path = parent
            .id
            .rsplit('\\')
            .next()
            .unwrap_or(&parent.id)
            .to_ascii_lowercase();
        let product_name = parent.bus_reported.clone();
        let video_name = camera.bus_reported.clone();
        let usb = usb_facts(
            port.vendor,
            port.product,
            Some(format!("{:04x}", port.bcd_device)),
            product_name,
            path,
            port.serial_index != 0,
            &descriptor,
        );
        observed.push(ObservedDevice {
            video_instance: camera.id.clone(),
            parent_instance: parent.id.clone(),
            hub_interface: hub_path,
            symbolic_link,
            video_name,
            usb,
            devnum: u32::from(port.address),
            port: address,
            serial_index: port.serial_index,
        });
    }
    observed.sort_by(|left, right| left.usb.path.cmp(&right.usb.path));
    observed
}

pub fn find_by_link(link: &str) -> Option<ObservedDevice> {
    scan()
        .into_iter()
        .find(|device| device.symbolic_link.eq_ignore_ascii_case(link))
}

pub fn present(instance: &str) -> bool {
    let name = wide(instance);
    let mut device: u32 = 0;
    let status = unsafe {
        CM_Locate_DevNodeW(
            &mut device,
            PCWSTR::from_raw(name.as_ptr()),
            CM_LOCATE_DEVNODE_NORMAL,
        )
    };
    if status != CR_SUCCESS {
        return false;
    }
    let mut flags = CM_DEVNODE_STATUS_FLAGS(0);
    let mut problem = CM_PROB(0);
    let status = unsafe { CM_Get_DevNode_Status(&mut flags, &mut problem, device, 0) };
    status == CR_SUCCESS && (flags.0 & DN_STARTED.0) != 0
}

pub fn read_serial(device: &ObservedDevice) -> Result<Option<String>> {
    if device.serial_index == 0 {
        return Ok(None);
    }
    let hub = open_hub(&device.hub_interface)?;
    string_descriptor(hub.0, device.port, device.serial_index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_helpers_decode_terminated_strings_and_lists() {
        let units: Vec<u16> = "OBSBOT\0Camera\0\0".encode_utf16().collect();
        let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        assert_eq!(string_value(&bytes), "OBSBOT");
        assert_eq!(list_value(&bytes), ["OBSBOT", "Camera"]);
    }

    #[test]
    fn u32_property_values_are_little_endian() {
        assert_eq!(u32_value(&[3, 0, 0, 0]), Some(3));
        assert_eq!(u32_value(&[1, 2]), None);
    }
}
