use obsbot_proto::{ExtensionUnit, Usb};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DescriptorFacts {
    pub interfaces: Vec<String>,
    pub extension_units: Vec<ExtensionUnit>,
}

fn guid(bytes: &[u8; 16]) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        u16::from_le_bytes([bytes[4], bytes[5]]),
        u16::from_le_bytes([bytes[6], bytes[7]]),
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

pub fn configuration(bytes: &[u8]) -> DescriptorFacts {
    let mut interfaces: BTreeMap<u32, String> = BTreeMap::new();
    let mut extension_units = Vec::new();
    let mut video_control = false;
    let mut offset = 0usize;
    while offset + 2 <= bytes.len() {
        let length = usize::from(bytes[offset]);
        if length < 2 || offset + length > bytes.len() {
            break;
        }
        let descriptor = &bytes[offset..offset + length];
        match descriptor[1] {
            0x04 if length >= 7 => {
                let number = u32::from(descriptor[2]);
                let class = format!("{:02x}", descriptor[5]);
                interfaces.insert(number, class);
                video_control = descriptor[5] == 0x0e && descriptor[6] == 0x01;
            }
            0x24 if video_control && length >= 21 && descriptor[2] == 0x06 => {
                let raw: [u8; 16] = descriptor[4..20].try_into().expect("16 GUID bytes");
                extension_units.push(ExtensionUnit {
                    unit: descriptor[3],
                    guid: guid(&raw),
                    controls: u32::from(descriptor[20]),
                });
            }
            _ => {}
        }
        offset += length;
    }
    DescriptorFacts {
        interfaces: interfaces.into_values().collect(),
        extension_units,
    }
}

pub fn hardware_id_parts(hardware_id: &str) -> Option<(u16, u16, Option<String>)> {
    let upper = hardware_id.to_ascii_uppercase();
    let vendor_marker = "VID_";
    let product_marker = "PID_";
    let vendor_at = upper.find(vendor_marker)? + vendor_marker.len();
    let product_at = upper.find(product_marker)? + product_marker.len();
    let vendor = u16::from_str_radix(upper.get(vendor_at..vendor_at + 4)?, 16).ok()?;
    let product = u16::from_str_radix(upper.get(product_at..product_at + 4)?, 16).ok()?;
    let revision = upper.find("REV_").and_then(|at| {
        upper
            .get(at + 4..at + 8)
            .map(|value| value.to_ascii_lowercase())
    });
    Some((vendor, product, revision))
}

pub fn usb_facts(
    vendor: u16,
    product: u16,
    revision: Option<String>,
    product_name: Option<String>,
    path: String,
    serial_present: bool,
    descriptor: &[u8],
) -> Usb {
    let facts = configuration(descriptor);
    Usb {
        vendor: format!("{vendor:04x}"),
        product: format!("{product:04x}"),
        product_name,
        bcd_device: revision.unwrap_or_default(),
        path,
        serial_present,
        interfaces: facts.interfaces,
        extension_units: facts.extension_units,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_parses_a_video_control_extension_unit() {
        let mut bytes = vec![7, 0x04, 0, 0, 0, 0x0e, 0x01];
        bytes.extend_from_slice(&[21, 0x24, 0x06, 9]);
        bytes.extend(0u8..16);
        bytes.push(0x1f);
        let facts = configuration(&bytes);
        assert_eq!(facts.interfaces, vec!["0e".to_string()]);
        assert_eq!(
            facts.extension_units,
            [ExtensionUnit {
                unit: 9,
                guid: "03020100-0504-0706-0809-0a0b0c0d0e0f".into(),
                controls: 0x1f,
            }]
        );
    }

    #[test]
    fn malformed_or_truncated_descriptors_are_ignored_without_panicking() {
        let video_control = [7, 0x04, 0, 0, 0, 0x0e, 0x01];
        let mut short_unit = video_control.to_vec();
        short_unit.extend_from_slice(&[20, 0x24, 0x06, 1]);
        short_unit.extend(std::iter::repeat_n(0, 16));
        let mut truncated = video_control.to_vec();
        truncated.extend_from_slice(&[21, 0x24, 0x06, 1, 2, 3]);
        let mut zero_length = video_control.to_vec();
        zero_length.extend_from_slice(&[0, 0, 0]);
        for bytes in [
            vec![],
            vec![1],
            vec![7, 0x04, 0, 0, 0, 0x0e],
            short_unit,
            truncated,
            zero_length,
        ] {
            let facts = configuration(&bytes);
            assert!(facts.extension_units.is_empty());
        }
    }
}
