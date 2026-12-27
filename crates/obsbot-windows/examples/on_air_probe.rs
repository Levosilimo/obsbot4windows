#[cfg(windows)]
fn main() {
    let streaming = std::env::args().any(|arg| arg == "stream");
    if streaming {
        stream_for(std::time::Duration::from_secs(6));
        return;
    }
    parent();
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn stream_for(duration: std::time::Duration) {
    use obsbot_device::contract::Bus;
    use obsbot_windows::windows_bus;
    use std::time::Instant;
    use windows::Win32::Media::MediaFoundation::{
        IMFAttributes, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
        MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_VERSION, MFCreateAttributes, MFCreateDeviceSource,
        MFCreateSourceReaderFromMediaSource, MFSTARTUP_FULL, MFShutdown, MFStartup,
    };
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::PCWSTR;

    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if let Err(error) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) } {
        println!("stream startup failed: {error}");
        return;
    }
    let found = windows_bus().scan();
    let Some(link) = found
        .iter()
        .find(|device| device.model.is_some())
        .and_then(|device| device.video_node.clone())
    else {
        println!("stream camera not found");
        let _ = unsafe { MFShutdown() };
        return;
    };
    let result = (|| -> Result<(), String> {
        let mut attributes: Option<IMFAttributes> = None;
        unsafe { MFCreateAttributes(&mut attributes, 2) }
            .map_err(|e| format!("attributes: {e}"))?;
        let attributes = attributes.ok_or("no attributes")?;
        unsafe {
            attributes.SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )
        }
        .map_err(|e| format!("source type: {e}"))?;
        let wide_link = wide(&link);
        unsafe {
            attributes.SetString(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
                PCWSTR::from_raw(wide_link.as_ptr()),
            )
        }
        .map_err(|e| format!("symbolic link: {e}"))?;
        let source = unsafe { MFCreateDeviceSource(&attributes) }
            .map_err(|e| format!("device source: {e}"))?;
        let reader =
            unsafe { MFCreateSourceReaderFromMediaSource(&source, None::<&IMFAttributes>) }
                .map_err(|e| format!("source reader: {e}"))?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let media_type = unsafe { reader.GetNativeMediaType(stream, 0) }
            .map_err(|e| format!("native media type: {e}"))?;
        unsafe { reader.SetCurrentMediaType(stream, None, &media_type) }
            .map_err(|e| format!("set media type: {e}"))?;
        let started = Instant::now();
        let mut samples = 0u32;
        while started.elapsed() < duration {
            let mut actual_stream = 0u32;
            let mut flags = 0u32;
            let mut timestamp = 0i64;
            let mut sample = None;
            unsafe {
                reader.ReadSample(
                    stream,
                    0,
                    Some(&mut actual_stream),
                    Some(&mut flags),
                    Some(&mut timestamp),
                    Some(&mut sample),
                )
            }
            .map_err(|e| format!("read sample: {e}"))?;
            samples += 1;
        }
        println!("stream_samples={samples}");
        Ok(())
    })();
    if let Err(error) = result {
        println!("stream_error={error}");
    } else {
        println!("stream_done=true");
    }
    let _ = unsafe { MFShutdown() };
}

#[cfg(windows)]
fn parent() {
    use obsbot_device::contract::{Bus, Ctx};
    use obsbot_windows::windows_bus;
    use std::process::Command;
    use std::time::{Duration, Instant};

    let bus = windows_bus();
    let found = bus.scan();
    let Some(device) = found.iter().find(|device| device.model.is_some()) else {
        println!("camera not found");
        return;
    };
    let mut camera = match bus.open(device) {
        Ok(camera) => camera,
        Err(error) => {
            println!("open_error={error}");
            return;
        }
    };
    match camera.read("on_air", &Ctx::none()) {
        Ok(values) => println!(
            "idle_active={:?} idle_apps={:?}",
            values.get("on_air.active"),
            values.get("on_air.apps")
        ),
        Err(error) => println!("idle_error={error}"),
    }
    let Ok(exe) = std::env::current_exe() else {
        println!("cannot find current exe");
        return;
    };
    let Ok(mut child) = Command::new(exe).arg("stream").spawn() else {
        println!("cannot spawn streamer");
        return;
    };
    std::thread::sleep(Duration::from_millis(1200));
    let started = Instant::now();
    let mut active_seen = false;
    while started.elapsed() < Duration::from_secs(8) {
        match camera.read("on_air", &Ctx::none()) {
            Ok(values) => {
                let active = values
                    .get("on_air.active")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false);
                let apps = values
                    .get("on_air.apps")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);
                println!(
                    "during active={} apps={} at_ms={}",
                    active,
                    apps,
                    started.elapsed().as_millis()
                );
                if active {
                    active_seen = true;
                    break;
                }
            }
            Err(error) => println!("during_error={error}"),
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let _ = child.wait();
    std::thread::sleep(Duration::from_millis(800));
    match camera.read("on_air", &Ctx::none()) {
        Ok(values) => println!(
            "after_active={:?} after_apps={:?} active_seen={}",
            values.get("on_air.active"),
            values.get("on_air.apps"),
            active_seen
        ),
        Err(error) => println!("after_error={error}"),
    }
}

#[cfg(not(windows))]
fn main() {
    println!("the on-air probe runs on Windows only");
}
