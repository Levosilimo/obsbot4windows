#[cfg(windows)]
fn main() {
    use obsbot_device::contract::Transport;
    use obsbot_windows::xu::TINY2LITE_XU_GUID;
    use std::ffi::c_void;
    use windows::Win32::Media::MediaFoundation::{
        IMFActivate, IMFAttributes, MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_VERSION, MFCreateAttributes,
        MFEnumDeviceSources, MFSTARTUP_FULL, MFShutdown, MFStartup,
    };
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};

    unsafe fn text(attributes: &IMFAttributes, key: *const windows::core::GUID) -> String {
        let mut pointer = windows::core::PWSTR::null();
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

    unsafe fn enumerate() -> Vec<(String, String)> {
        let mut attributes: Option<IMFAttributes> = None;
        unsafe { MFCreateAttributes(&mut attributes, 1) }.unwrap();
        let attributes = attributes.unwrap();
        unsafe {
            attributes
                .SetGUID(
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
                )
                .unwrap()
        };
        let mut raw: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        unsafe { MFEnumDeviceSources(&attributes, &mut raw, &mut count) }.unwrap();
        let mut devices = Vec::new();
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
                devices.push((name, link));
            }
            unsafe { CoTaskMemFree(Some(raw.cast::<c_void>())) };
        }
        devices
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            println!("MFStartup failed: {error}");
            return;
        }
    }
    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }
    let devices = unsafe { enumerate() };
    for (name, link) in &devices {
        println!("device name={name} link={link}");
    }
    let Some((name, link)) = devices
        .iter()
        .find(|(name, link)| {
            let lower_name = name.to_ascii_lowercase();
            let lower_link = link.to_ascii_lowercase();
            lower_link.contains("vid_3564&pid_fef9") || lower_name.contains("obsbot")
        })
        .or_else(|| devices.first())
    else {
        println!("no video input devices");
        unsafe {
            let _ = MFShutdown();
        }
        return;
    };
    println!("selected name={name} link={link}");
    let mut xu = match obsbot_windows::open_media_foundation(link, TINY2LITE_XU_GUID) {
        Ok(xu) => {
            println!("source=media_foundation");
            xu
        }
        Err(error) => {
            println!("media_foundation failed: {error}");
            match obsbot_windows::open_directshow(link, TINY2LITE_XU_GUID) {
                Ok(xu) => {
                    println!("source=directshow");
                    xu
                }
                Err(error) => {
                    println!("directshow failed: {error}");
                    unsafe {
                        let _ = MFShutdown();
                    }
                    return;
                }
            }
        }
    };
    println!("node_id={}", xu.node_id());
    println!("xu_guid={}", xu.property_set());
    for selector in [6u8, 2u8, 0x0cu8, 0x0du8] {
        match Transport::xu_len(&mut xu, selector) {
            Ok(length) => println!("selector {selector:#04x} len={length}"),
            Err(error) => println!("selector {selector:#04x} len failed: {error}"),
        }
    }
    let mut status_buf = [0u8; 60];
    match Transport::xu_get(&mut xu, 6, &mut status_buf) {
        Ok(()) => {
            println!("status_hex={}", hex(&status_buf));
            let status = obsbot_device::models::tiny2lite::decode::status(&status_buf);
            println!("status_decoded={status:?}");
        }
        Err(error) => println!("status read failed: {error}"),
    }
    let seq = obsbot_device::family::link::process_sequence().next();
    let query = obsbot_device::family::frame::query_frame(0x0d, 0x0408, seq);
    match Transport::xu_set(&mut xu, 2, &query) {
        Ok(()) => {
            let mut last = [0u8; 60];
            let value = obsbot_device::family::link::poll(
                0x0408,
                seq,
                obsbot_device::family::link::Timing::CAMERA.reply_gap,
                || {
                    let mut buffer = [0u8; 60];
                    Transport::xu_get(&mut xu, 2, &mut buffer)?;
                    last = buffer;
                    Ok(buffer)
                },
            );
            println!("firmware_reply_hex={}", hex(&last));
            match value {
                Ok(data) => {
                    println!("firmware_value_hex={}", hex(&data));
                    println!(
                        "firmware_decoded={:?}",
                        obsbot_device::models::tiny2lite::decode::firmware(&data)
                    );
                }
                Err(error) => println!("firmware query failed: {error}"),
            }
        }
        Err(error) => println!("firmware query write failed: {error}"),
    }
    unsafe {
        let _ = MFShutdown();
    }
}

#[cfg(not(windows))]
fn main() {
    println!("the probe runs on Windows only");
}
