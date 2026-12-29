#[cfg(windows)]
fn main() {
    use obsbot_device::contract::Transport;
    use obsbot_device::family::frame::{parse_answer, query_frame, query_frame_with};
    use obsbot_device::family::link::{Timing, process_sequence};
    use obsbot_windows::xu::TINY2LITE_XU_GUID;
    use std::ffi::c_void;
    use std::thread::sleep;
    use std::time::Duration;
    use windows::Win32::Devices::Usb::IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Media::MediaFoundation::{
        IMFActivate, IMFAttributes, MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_VERSION, MFCreateAttributes,
        MFEnumDeviceSources, MFSTARTUP_FULL, MFShutdown, MFStartup,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::core::{PCWSTR, PWSTR};

    unsafe fn text(attributes: &IMFAttributes, key: *const windows::core::GUID) -> String {
        let mut pointer = PWSTR::null();
        let mut length = 0u32;
        match unsafe { attributes.GetAllocatedString(key, &mut pointer, &mut length) } {
            Ok(()) => {
                let value = unsafe { pointer.to_string() }.unwrap_or_default();
                unsafe { CoTaskMemFree(Some(pointer.0.cast::<c_void>())) };
                value
            }
            Err(_) => String::new(),
        }
    }

    unsafe fn find_link() -> Option<String> {
        let mut attributes: Option<IMFAttributes> = None;
        unsafe { MFCreateAttributes(&mut attributes, 1) }.ok()?;
        let attributes = attributes?;
        unsafe {
            attributes
                .SetGUID(
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
                )
                .ok()?
        };
        let mut raw: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        unsafe { MFEnumDeviceSources(&attributes, &mut raw, &mut count) }.ok()?;
        let mut found = None;
        if !raw.is_null() {
            let slice = unsafe { std::slice::from_raw_parts(raw, count as usize) };
            for activation in slice.iter().flatten() {
                let name = unsafe { text(activation, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME) };
                let link = unsafe {
                    text(
                        activation,
                        &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
                    )
                };
                let lower_name = name.to_ascii_lowercase();
                let lower_link = link.to_ascii_lowercase();
                if lower_link.contains("vid_3564&pid_fef9") || lower_name.contains("obsbot") {
                    println!("selected name={name}");
                    found = Some(link);
                }
            }
            unsafe { CoTaskMemFree(Some(raw.cast::<c_void>())) };
        }
        found
    }

    fn hex(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn descriptor(hub_path: &str, port: u32) -> Result<Vec<u8>, String> {
        let name = wide(hub_path);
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
        .map_err(|error| format!("open hub failed: {}", error.message()))?;
        let mut buffer = vec![0u8; 12 + 4096];
        buffer[0..4].copy_from_slice(&port.to_le_bytes());
        buffer[4..12].copy_from_slice(&[0x80, 0x06, 0x00, 0x02, 0x00, 0x00, 0xff, 0x01]);
        let mut returned = 0u32;
        let result = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION,
                Some(buffer.as_ptr().cast()),
                buffer.len() as u32,
                Some(buffer.as_mut_ptr().cast()),
                buffer.len() as u32,
                Some(&mut returned),
                None,
            )
        };
        unsafe {
            let _ = CloseHandle(handle);
        }
        result.map_err(|error| format!("descriptor ioctl failed: {}", error.message()))?;
        let total = (returned as usize).min(buffer.len());
        if total <= 12 {
            return Err("descriptor returned no data".into());
        }
        Ok(buffer[12..total].to_vec())
    }

    fn bytes(text: &str) -> Vec<u8> {
        let text = text.strip_prefix("0x").unwrap_or(text);
        let mut out = Vec::new();
        let mut index = 0;
        while index + 1 < text.len() {
            if let Ok(value) = u8::from_str_radix(&text[index..index + 2], 16) {
                out.push(value);
            }
            index += 2;
        }
        out
    }

    fn parse_u16(text: &str) -> Option<u16> {
        if let Some(hex) = text.strip_prefix("0x") {
            u16::from_str_radix(hex, 16).ok()
        } else {
            text.parse::<u16>().ok()
        }
    }

    fn parse_hex_arg(text: &str) -> Option<u8> {
        let value = if let Some(hex) = text.strip_prefix("0x") {
            u8::from_str_radix(hex, 16).ok()?
        } else {
            text.parse::<u8>().ok()?
        };
        Some(value)
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            println!("MFStartup failed: {error}");
            return;
        }
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let devices = obsbot_windows::windows::enumerate::scan();
    if let Some(device) = devices
        .iter()
        .find(|device| device.usb.vendor == "3564" && device.usb.product == "fef9")
    {
        println!(
            "descriptor_product vendor={} product={} bcd={} interfaces={:?} serial_present={}",
            device.usb.vendor,
            device.usb.product,
            device.usb.bcd_device,
            device.usb.interfaces,
            device.usb.serial_present
        );
        match descriptor(&device.hub_interface, device.port) {
            Ok(bytes) => println!("config_descriptor_hex={}", hex(&bytes)),
            Err(error) => println!("config_descriptor_error={error}"),
        }
    } else {
        println!("no matching usb device in scan");
    }

    let Some(link) = (unsafe { find_link() }) else {
        println!("camera not found");
        unsafe {
            let _ = MFShutdown();
        }
        return;
    };
    let mut xu = match obsbot_windows::open_media_foundation(&link, TINY2LITE_XU_GUID) {
        Ok(xu) => xu,
        Err(error) => {
            println!("open_media_foundation failed: {error}");
            unsafe {
                let _ = MFShutdown();
            }
            return;
        }
    };
    println!(
        "node_id={} property_set={}",
        xu.node_id(),
        xu.property_set()
    );

    if args.first().map(String::as_str) == Some("getwith") {
        let receiver = args.get(1).and_then(|value| parse_hex_arg(value));
        let command = args.get(2).and_then(|value| parse_u16(value));
        let payload = args.get(3).map(|value| bytes(value)).unwrap_or_default();
        if let (Some(receiver), Some(command)) = (receiver, command) {
            let seq = process_sequence().next();
            let query = query_frame_with(receiver, command, &payload, seq);
            let sent = Transport::xu_set(&mut xu, 2, &query);
            println!(
                "getwith receiver={receiver:#04x} cmd={command:#06x} payload={} seq={seq:#06x} sent={sent:?}",
                hex(&payload)
            );
            if sent.is_ok() {
                let mut last = [0u8; 60];
                let mut answered = false;
                for attempt in 0..20u8 {
                    sleep(Timing::CAMERA.reply_gap);
                    if let Err(error) = Transport::xu_get(&mut xu, 2, &mut last) {
                        println!("getwith read_failed={error}");
                        break;
                    }
                    if let Some(answer) = parse_answer(&last, seq, command) {
                        match answer {
                            obsbot_device::family::frame::Answer::Value(data) => println!(
                                "getwith answer=value attempt={attempt} len={} hex={}",
                                data.len(),
                                hex(data)
                            ),
                            obsbot_device::family::frame::Answer::Rejected(code) => {
                                println!("getwith answer=rejected attempt={attempt} code={code}")
                            }
                            obsbot_device::family::frame::Answer::Empty => {
                                println!("getwith answer=empty attempt={attempt}")
                            }
                        }
                        answered = true;
                        break;
                    }
                }
                if !answered {
                    println!("getwith answer=none raw={}", hex(&last));
                }
            }
        } else {
            println!("getwith needs receiver, command and payload hex");
        }
        unsafe {
            let _ = MFShutdown();
        }
        return;
    }

    if args.first().map(String::as_str) == Some("framed") {
        let receiver = args.get(1).and_then(|value| parse_hex_arg(value));
        let commands: Vec<u16> = args
            .iter()
            .skip(2)
            .filter_map(|value| parse_u16(value))
            .collect();
        if let Some(receiver) = receiver {
            let mut aborted = false;
            for command in commands {
                let seq = process_sequence().next();
                let query = query_frame(receiver, command, seq);
                let sent = Transport::xu_set(&mut xu, 2, &query);
                println!(
                    "framed receiver={receiver:#04x} cmd={command:#06x} seq={seq:#06x} sent={sent:?}"
                );
                if sent.is_err() {
                    break;
                }
                let mut last = [0u8; 60];
                let mut answered = false;
                for attempt in 0..20u8 {
                    sleep(Timing::CAMERA.reply_gap);
                    match Transport::xu_get(&mut xu, 2, &mut last) {
                        Ok(()) => {}
                        Err(error) => {
                            println!("framed read_failed={error}");
                            aborted = true;
                            break;
                        }
                    }
                    if let Some(answer) = parse_answer(&last, seq, command) {
                        match answer {
                            obsbot_device::family::frame::Answer::Value(data) => println!(
                                "framed answer=value attempt={attempt} len={} hex={}",
                                data.len(),
                                hex(data)
                            ),
                            obsbot_device::family::frame::Answer::Rejected(code) => println!(
                                "framed answer=rejected attempt={attempt} code={code} raw={}",
                                hex(&last)
                            ),
                            obsbot_device::family::frame::Answer::Empty => {
                                println!("framed answer=empty attempt={attempt} raw={}", hex(&last))
                            }
                        }
                        answered = true;
                        break;
                    }
                }
                if aborted {
                    break;
                }
                if !answered {
                    println!("framed answer=none raw={}", hex(&last));
                }
                let mut status = [0u8; 60];
                if let Err(error) = Transport::xu_get(&mut xu, 6, &mut status) {
                    println!("liveness_failed={error}");
                    break;
                }
                sleep(Duration::from_millis(100));
            }
        } else {
            println!("framed mode needs a receiver hex byte");
        }
        unsafe {
            let _ = MFShutdown();
        }
        return;
    }

    let mut sweep_from = None;
    let mut sweep_to = None;
    if args.first().map(String::as_str) == Some("sweep") {
        sweep_from = args
            .get(1)
            .and_then(|value| parse_hex_arg(value))
            .or(Some(1));
        sweep_to = args
            .get(2)
            .and_then(|value| parse_hex_arg(value))
            .or(Some(0x3f));
    } else if !args.is_empty() {
        for arg in &args {
            if let Some(selector) = parse_hex_arg(arg) {
                match Transport::xu_len(&mut xu, selector) {
                    Ok(length) => {
                        println!("selector {selector:#04x} len={length}");
                        if length > 0 && length <= 1024 {
                            let mut data = vec![0u8; usize::from(length)];
                            match Transport::xu_get(&mut xu, selector, &mut data) {
                                Ok(()) => println!("selector {selector:#04x} cur={}", hex(&data)),
                                Err(error) => {
                                    println!("selector {selector:#04x} get failed: {error}")
                                }
                            }
                        }
                    }
                    Err(error) => println!("selector {selector:#04x} len failed: {error}"),
                }
            }
        }
    }

    if let (Some(from), Some(to)) = (sweep_from, sweep_to) {
        let mut consecutive_errors = 0u32;
        for selector in from..=to {
            let result = Transport::xu_len(&mut xu, selector);
            match result {
                Ok(length) => {
                    consecutive_errors = 0;
                    println!("selector {selector:#04x} len={length}");
                    if length > 0 && length <= 512 {
                        let mut data = vec![0u8; usize::from(length)];
                        match Transport::xu_get(&mut xu, selector, &mut data) {
                            Ok(()) => println!("selector {selector:#04x} cur={}", hex(&data)),
                            Err(error) => {
                                println!("selector {selector:#04x} get failed: {error}");
                                if matches!(error, obsbot_device::contract::CameraError::Gone) {
                                    println!("abort=gone");
                                    break;
                                }
                            }
                        }
                    } else if length > 512 {
                        println!("selector {selector:#04x} skipped_get length={length}");
                    }
                }
                Err(error) => {
                    consecutive_errors += 1;
                    println!("selector {selector:#04x} len failed: {error}");
                    if matches!(error, obsbot_device::contract::CameraError::Gone)
                        || consecutive_errors >= 3
                    {
                        println!("abort=consecutive_errors_{consecutive_errors}");
                        break;
                    }
                }
            }
            sleep(Duration::from_millis(40));
        }
    }

    let mut status = [0u8; 60];
    match Transport::xu_get(&mut xu, 6, &mut status) {
        Ok(()) => println!("status_after_hex={}", hex(&status)),
        Err(error) => println!("status_after_failed={error}"),
    }
    unsafe {
        let _ = MFShutdown();
    }
}

#[cfg(not(windows))]
fn main() {
    println!("the protocol probe runs on Windows only");
}
