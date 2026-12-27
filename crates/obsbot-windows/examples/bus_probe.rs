#[cfg(windows)]
fn main() {
    use obsbot_device::contract::{Bus, Ctx};
    use obsbot_windows::windows::lock::{NODE_LOCK_WAIT, NamedLock};
    use obsbot_windows::windows_bus;
    use std::thread;
    use std::time::Duration;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::core::PCWSTR;

    let bus = windows_bus();
    let found = bus.scan();
    println!("scan_count={}", found.len());
    for device in &found {
        println!(
            "scan path={} devnum={} model={} vendor={} product={} bcd={} product_name={:?} interfaces={:?} units={:?} serial_present={} link={}",
            device.usb.path,
            device.devnum,
            device.model.map(|model| model.key).unwrap_or("unsupported"),
            device.usb.vendor,
            device.usb.product,
            device.usb.bcd_device,
            device.usb.product_name,
            device.usb.interfaces,
            device
                .usb
                .extension_units
                .iter()
                .map(|unit| format!("{}:{}:{}", unit.unit, unit.guid, unit.controls))
                .collect::<Vec<_>>(),
            device.usb.serial_present,
            device.video_node.as_deref().unwrap_or("")
        );
    }
    if let Some(device) = found.iter().find(|device| device.model.is_some()) {
        match bus.open(device) {
            Ok(mut camera) => {
                println!("open=Ok");
                match camera.read("status", &Ctx::none()) {
                    Ok(values) => println!(
                        "status_asleep={:?} status_values={}",
                        values.get("asleep"),
                        values.len()
                    ),
                    Err(error) => println!("status_error={error}"),
                }
                match camera.read("usb", &Ctx::none()) {
                    Ok(values) => println!("usb_name={:?}", values.get("usb.name")),
                    Err(error) => println!("usb_error={error}"),
                }
                match camera.read("on_air", &Ctx::none()) {
                    Ok(values) => println!(
                        "on_air_active={:?} on_air_apps={:?}",
                        values.get("on_air.active"),
                        values.get("on_air.apps")
                    ),
                    Err(error) => println!("on_air_error={error}"),
                }
            }
            Err(error) => println!("open_error={error}"),
        }
        let name = wide_path(device.video_node.as_deref().unwrap_or(""));
        let exclusive = unsafe {
            CreateFileW(
                PCWSTR::from_raw(name.as_ptr()),
                0x8000_0000 | 0x4000_0000,
                windows::Win32::Storage::FileSystem::FILE_SHARE_MODE(0),
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        match exclusive {
            Ok(handle) => {
                println!("create_file_exclusive=Ok");
                let _ = unsafe { CloseHandle(handle) };
            }
            Err(error) => println!("create_file_exclusive=Err({:#010x})", error.code().0),
        }
        let shared = unsafe {
            CreateFileW(
                PCWSTR::from_raw(name.as_ptr()),
                0x8000_0000 | 0x4000_0000,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        match shared {
            Ok(handle) => {
                println!("create_file_shared=Ok");
                let _ = unsafe { CloseHandle(handle) };
            }
            Err(error) => println!("create_file_shared=Err({:#010x})", error.code().0),
        }
    }
    println!("lock_wait_seconds={}", NODE_LOCK_WAIT.as_secs());
    let mut first = NamedLock::for_camera("obsbot-bus-probe");
    println!(
        "lock_first={:?}",
        first.hold_for(Duration::from_millis(200))
    );
    let blocked = thread::spawn(|| {
        let mut second = NamedLock::for_camera("obsbot-bus-probe");
        second.hold_for(Duration::from_millis(150))
    });
    println!("lock_contention={:?}", blocked.join().expect("lock thread"));
    first.release();
    let mut after = NamedLock::for_camera("obsbot-bus-probe");
    println!(
        "lock_after_release={:?}",
        after.hold_for(Duration::from_millis(200))
    );
    after.release();
}

#[cfg(windows)]
fn wide_path(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(not(windows))]
fn main() {
    println!("the bus probe runs on Windows only");
}
