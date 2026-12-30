#[cfg(windows)]
fn main() {
    use obsbot_device::contract::Transport;
    use obsbot_device::family::frame::{frame, parse_answer, query_frame, query_frame_with};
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

    fn crc16(data: &[u8]) -> u16 {
        let mut crc = 0xffffu16;
        for byte in data {
            crc ^= u16::from(*byte);
            for _ in 0..8 {
                if crc & 1 != 0 {
                    crc = (crc >> 1) ^ 0xa001;
                } else {
                    crc >>= 1;
                }
            }
        }
        !crc
    }

    fn xu_read<T: obsbot_device::contract::Transport>(
        xu: &mut T,
        selector: u8,
        label: &str,
    ) -> Result<[u8; 60], String> {
        let mut buf = [0u8; 60];
        unsafe { std::ptr::write_volatile(&mut buf, [0u8; 60]) };
        let ptr = buf.as_mut_ptr();
        let slice = unsafe { std::slice::from_raw_parts_mut(ptr, 60) };
        xu.xu_get(selector, slice)
            .map_err(|error| format!("{label} selector={selector:#04x} get: {error:?}"))?;
        Ok(buf)
    }

    fn transfer_download<T: obsbot_device::contract::Transport>(
        xu: &mut T,
        selector: u8,
        filename: &str,
        out: &str,
    ) -> Result<(), String> {
        let reset = [1u8; 60];
        xu.xu_set(selector, &reset)
            .map_err(|error| format!("reset: {error:?}"))?;
        sleep(Duration::from_millis(50));
        let mut meta = [0u8; 60];
        meta[1..5].copy_from_slice(&0x0360_0600u32.to_le_bytes());
        let name = filename.as_bytes();
        let n = name.len().min(52);
        meta[7..7 + n].copy_from_slice(&name[..n]);
        xu.xu_set(selector, &meta)
            .map_err(|error| format!("meta: {error:?}"))?;
        sleep(Duration::from_millis(150));
        let status = xu_read(xu, selector, "info")?;
        println!("download info={}", hex(&status));
        if status[0] != 1 || status[1] != 1 {
            let _ = xu.xu_set(selector, &reset);
            return Err(format!(
                "no image: info_state={} image_state={}",
                status[0], status[1]
            ));
        }
        let total = u32::from_le_bytes([status[6], status[7], status[8], status[9]]);
        println!("download total={total} tail={}", hex(&status[10..16]));
        let mut data = Vec::new();
        let mut seq: u32 = 1;
        let mut errors = 0u32;
        while data.len() < total as usize {
            sleep(Duration::from_millis(20));
            let packet = match xu_read(xu, selector, "packet") {
                Ok(packet) => packet,
                Err(error) => {
                    errors += 1;
                    println!("download read_error={error} errors={errors}");
                    if errors >= 7 {
                        let _ = xu.xu_set(selector, &reset);
                        return Err("too many read errors".into());
                    }
                    continue;
                }
            };
            if packet[0] != 2 {
                if packet[0] == 3 {
                    sleep(Duration::from_millis(5));
                    continue;
                }
                errors += 1;
                println!("download packet_type={} hex={}", packet[0], hex(&packet));
                if errors >= 7 {
                    let _ = xu.xu_set(selector, &reset);
                    return Err("unexpected packet type".into());
                }
                continue;
            }
            errors = 0;
            let packet_seq = u32::from_le_bytes([packet[1], packet[2], packet[3], packet[4]]);
            let crc = u16::from_le_bytes([packet[5], packet[6]]);
            let len = u16::from_le_bytes([packet[7], packet[8]]) as usize;
            if len > 51 {
                println!("download bad_len={len}");
                break;
            }
            if packet_seq != seq {
                let mut ack = [0u8; 60];
                ack[0] = 3;
                ack[1..5].copy_from_slice(&seq.to_le_bytes());
                let _ = xu.xu_set(selector, &ack);
                sleep(Duration::from_millis(20));
                continue;
            }
            let body = &packet[..9 + len];
            let calc = crc16(body);
            if crc != calc {
                println!("download crc device={crc:#06x} calc={calc:#06x}");
            }
            data.extend_from_slice(&packet[9..9 + len]);
            seq += 1;
        }
        let _ = xu.xu_set(selector, &reset);
        std::fs::write(out, &data).map_err(|error| format!("write {out}: {error}"))?;
        println!("download wrote={} bytes to {out}", data.len());
        Ok(())
    }

    fn transfer_upload<T: obsbot_device::contract::Transport>(
        xu: &mut T,
        selector: u8,
        filename: &str,
        path: &str,
    ) -> Result<(), String> {
        let data = std::fs::read(path).map_err(|error| format!("read {path}: {error}"))?;
        let reset = [1u8; 60];
        xu.xu_set(selector, &reset)
            .map_err(|error| format!("reset: {error:?}"))?;
        sleep(Duration::from_millis(50));
        let mut meta = [0u8; 60];
        meta[0] = 0;
        meta[1..5].copy_from_slice(&(data.len() as u32).to_le_bytes());
        meta[5..7].copy_from_slice(&0x33u16.to_le_bytes());
        let name = filename.as_bytes();
        let n = name.len().min(52);
        meta[7..7 + n].copy_from_slice(&name[..n]);
        xu.xu_set(selector, &meta)
            .map_err(|error| format!("meta: {error:?}"))?;
        sleep(Duration::from_millis(150));
        println!("upload meta_state={}", hex(&xu_read(xu, selector, "meta")?));
        let mut seq = 1u32;
        for chunk in data.chunks(0x33) {
            let mut frame = [0u8; 60];
            frame[0] = 4;
            frame[1..5].copy_from_slice(&seq.to_le_bytes());
            frame[7..9].copy_from_slice(&(chunk.len() as u16).to_le_bytes());
            frame[9..9 + chunk.len()].copy_from_slice(chunk);
            let crc = crc16(&frame[1..9 + chunk.len()]);
            frame[5..7].copy_from_slice(&crc.to_le_bytes());
            xu.xu_set(selector, &frame)
                .map_err(|error| format!("data seq={seq}: {error:?}"))?;
            if seq.is_multiple_of(50) {
                sleep(Duration::from_millis(2));
            }
            seq += 1;
        }
        println!("upload queued seq={}", seq - 1);
        let mut done = false;
        for _ in 0..100 {
            sleep(Duration::from_millis(20));
            let status = match xu_read(xu, selector, "status") {
                Ok(status) => status,
                Err(error) => {
                    println!("upload poll_error={error}");
                    continue;
                }
            };
            let state = status[0];
            let done_seq = u32::from_le_bytes([status[1], status[2], status[3], status[4]]);
            let file_len = u32::from_le_bytes([status[5], status[6], status[7], status[8]]);
            println!(
                "upload poll state={state} done_seq={done_seq} file_len={file_len} hex={}",
                hex(&status)
            );
            if state == 2 {
                done = true;
                break;
            }
            if state == 1 && done_seq + 1 < seq {
                let resend = done_seq + 1;
                let offset = ((resend - 1) as usize) * 0x33;
                if offset < data.len() {
                    let chunk = &data[offset..(offset + 0x33).min(data.len())];
                    let mut frame = [0u8; 60];
                    frame[0] = 4;
                    frame[1..5].copy_from_slice(&resend.to_le_bytes());
                    frame[7..9].copy_from_slice(&(chunk.len() as u16).to_le_bytes());
                    frame[9..9 + chunk.len()].copy_from_slice(chunk);
                    let crc = crc16(&frame[1..9 + chunk.len()]);
                    frame[5..7].copy_from_slice(&crc.to_le_bytes());
                    let _ = xu.xu_set(selector, &frame);
                    sleep(Duration::from_millis(30));
                }
            }
        }
        let _ = xu.xu_set(selector, &reset);
        if done {
            Ok(())
        } else {
            Err("upload did not report complete".into())
        }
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

    if args.first().map(String::as_str) == Some("short") {
        let selector = args
            .get(1)
            .and_then(|value| parse_hex_arg(value))
            .unwrap_or(6);
        let payload = args.get(2).map(|value| bytes(value)).unwrap_or_default();
        if payload.is_empty() {
            println!("short needs selector and hex payload");
        } else {
            let result = Transport::xu_set(&mut xu, selector, &payload);
            println!(
                "short selector={selector:#04x} payload={} result={result:?}",
                hex(&payload)
            );
            sleep(Duration::from_millis(150));
            let mut data = [0u8; 60];
            match Transport::xu_get(&mut xu, selector, &mut data) {
                Ok(()) => println!("short selector={selector:#04x} cur={}", hex(&data)),
                Err(error) => println!("short selector={selector:#04x} get={error:?}"),
            }
        }
        unsafe {
            let _ = MFShutdown();
        }
        return;
    }

    if args.first().map(String::as_str) == Some("transfer") {
        let sub = args.get(1).map(String::as_str).unwrap_or("state");
        for selector in [3u8, 4u8, 5u8] {
            match Transport::xu_len(&mut xu, selector) {
                Ok(length) => {
                    println!("transfer selector={selector:#04x} len={length}");
                    if length == 60 {
                        let mut data = [0u8; 60];
                        match Transport::xu_get(&mut xu, selector, &mut data) {
                            Ok(()) => {
                                println!("transfer selector={selector:#04x} cur={}", hex(&data))
                            }
                            Err(error) => {
                                println!("transfer selector={selector:#04x} get={error:?}")
                            }
                        }
                    }
                }
                Err(error) => println!("transfer selector={selector:#04x} len_error={error:?}"),
            }
            sleep(Duration::from_millis(40));
        }
        if sub == "init" || sub == "reset" {
            let selector = args
                .get(2)
                .and_then(|value| parse_hex_arg(value))
                .unwrap_or(3);
            let frame = [0u8; 60];
            let mut frame = frame;
            frame[0] = 1;
            let result = Transport::xu_set(&mut xu, selector, &frame);
            println!("transfer selector={selector:#04x} set_state1={result:?}");
            if result.is_ok() {
                sleep(Duration::from_millis(100));
                let mut data = [0u8; 60];
                match Transport::xu_get(&mut xu, selector, &mut data) {
                    Ok(()) => println!("transfer selector={selector:#04x} after={}", hex(&data)),
                    Err(error) => {
                        println!("transfer selector={selector:#04x} after_error={error:?}")
                    }
                }
            }
        }
        if sub == "download" {
            let selector = args
                .get(2)
                .and_then(|value| parse_hex_arg(value))
                .unwrap_or(4);
            let filename = args
                .get(3)
                .map(String::as_str)
                .unwrap_or("/app/private/mask0.jpg");
            let out = args
                .get(4)
                .cloned()
                .unwrap_or_else(|| "download.bin".to_string());
            match transfer_download(&mut xu, selector, filename, &out) {
                Ok(()) => println!("download result=ok out={out}"),
                Err(error) => println!("download result=error {error}"),
            }
        }
        if sub == "upload" {
            let selector = args
                .get(2)
                .and_then(|value| parse_hex_arg(value))
                .unwrap_or(5);
            let filename = args
                .get(3)
                .map(String::as_str)
                .unwrap_or("/app/private/mask0.jpg");
            let path = args
                .get(4)
                .cloned()
                .unwrap_or_else(|| "upload.jpg".to_string());
            match transfer_upload(&mut xu, selector, filename, &path) {
                Ok(()) => println!("upload result=ok path={path}"),
                Err(error) => println!("upload result=error {error}"),
            }
        }
        if sub == "meta" {
            let selector = args
                .get(2)
                .and_then(|value| parse_hex_arg(value))
                .unwrap_or(3);
            let length: u32 = args
                .get(3)
                .and_then(|value| value.parse().ok())
                .unwrap_or(0);
            let name = args
                .get(4)
                .map(String::as_str)
                .unwrap_or("/app/private/mask0.jpg");
            let mut frame = [0u8; 60];
            frame[0] = 0;
            frame[1..5].copy_from_slice(&length.to_le_bytes());
            frame[5..7].copy_from_slice(&0x33u16.to_le_bytes());
            let name_bytes = name.as_bytes();
            let copy_len = name_bytes.len().min(frame.len() - 7);
            frame[7..7 + copy_len].copy_from_slice(&name_bytes[..copy_len]);
            let result = Transport::xu_set(&mut xu, selector, &frame);
            println!(
                "transfer selector={selector:#04x} meta length={length} name={name} set={result:?}"
            );
            sleep(Duration::from_millis(200));
            let mut data = [0u8; 60];
            match Transport::xu_get(&mut xu, selector, &mut data) {
                Ok(()) => println!(
                    "transfer selector={selector:#04x} meta_state={}",
                    hex(&data)
                ),
                Err(error) => println!("transfer selector={selector:#04x} meta_error={error:?}"),
            }
            let reset = [1u8];
            let mut frame = [0u8; 60];
            frame[0] = reset[0];
            let reset_result = Transport::xu_set(&mut xu, selector, &frame);
            println!("transfer selector={selector:#04x} reset={reset_result:?}");
        }
        unsafe {
            let _ = MFShutdown();
        }
        return;
    }

    if args.first().map(String::as_str) == Some("setwith") {
        let receiver = args.get(1).and_then(|value| parse_hex_arg(value));
        let command = args.get(2).and_then(|value| parse_u16(value));
        let payload = args.get(3).map(|value| bytes(value)).unwrap_or_default();
        if let (Some(receiver), Some(command)) = (receiver, command) {
            let seq = process_sequence().next();
            let packet = frame(receiver, command, &payload, seq);
            let sent = Transport::xu_set(&mut xu, 2, &packet);
            println!(
                "setwith receiver={receiver:#04x} cmd={command:#06x} payload={} seq={seq:#06x} sent={sent:?}",
                hex(&payload)
            );
            if sent.is_ok() {
                let mut last = [0u8; 60];
                let mut answered = false;
                for attempt in 0..20u8 {
                    sleep(Timing::CAMERA.reply_gap);
                    if let Err(error) = Transport::xu_get(&mut xu, 2, &mut last) {
                        println!("setwith read_failed={error}");
                        break;
                    }
                    if let Some(answer) = parse_answer(&last, seq, command) {
                        match answer {
                            obsbot_device::family::frame::Answer::Value(data) => println!(
                                "setwith answer=value attempt={attempt} len={} hex={}",
                                data.len(),
                                hex(data)
                            ),
                            obsbot_device::family::frame::Answer::Rejected(code) => {
                                println!("setwith answer=rejected attempt={attempt} code={code}")
                            }
                            obsbot_device::family::frame::Answer::Empty => {
                                println!("setwith answer=empty attempt={attempt}")
                            }
                        }
                        answered = true;
                        break;
                    }
                }
                if !answered {
                    println!("setwith answer=none raw={}", hex(&last));
                }
            }
        } else {
            println!("setwith needs receiver, command and payload hex");
        }
        unsafe {
            let _ = MFShutdown();
        }
        return;
    }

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
