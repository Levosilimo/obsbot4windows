#[cfg(windows)]
use obsbot_device::models::fake::FakeBus;
#[cfg(windows)]
use obsbot4linuxd::Config;
#[cfg(windows)]
use obsbot4linuxd::args::{self, Args, USAGE};
#[cfg(windows)]
use std::process::ExitCode;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::sync::{Arc, OnceLock};
#[cfg(windows)]
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_SHUTDOWN_EVENT, SetConsoleCtrlHandler,
};

#[cfg(windows)]
static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();

#[cfg(windows)]
unsafe extern "system" fn console_handler(ctrl_type: u32) -> windows::core::BOOL {
    if matches!(
        ctrl_type,
        CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT | CTRL_SHUTDOWN_EVENT
    ) && let Some(stop) = STOP.get()
    {
        stop.store(true, Ordering::SeqCst);
        return windows::core::BOOL(1);
    }
    windows::core::BOOL(0)
}

#[cfg(windows)]
fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let fake = match args::parse(&argv) {
        Err(error) => {
            eprintln!("obsbot4windowsd: {error}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        Ok(Args::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Args::Version) => {
            println!("obsbot4windowsd {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Args::Run { fake }) => fake,
    };
    let Some(endpoint) = obsbot_proto::ipc::endpoint_path() else {
        eprintln!("obsbot4windowsd: cannot determine the named pipe path");
        return ExitCode::FAILURE;
    };
    let mut config = Config::new(endpoint);
    if let Some(models) = fake {
        let keys: Vec<&str> = models.iter().map(String::as_str).collect();
        match FakeBus::new(&keys) {
            Ok(bus) => config.fake = Some(Arc::new(bus)),
            Err(error) => {
                eprintln!("obsbot4windowsd: {error}");
                return ExitCode::from(2);
            }
        }
    }
    let _ = STOP.set(config.stop.clone());
    if let Err(error) = unsafe { SetConsoleCtrlHandler(Some(console_handler), true) } {
        eprintln!("obsbot4windowsd: cannot install the console handler: {error}");
        return ExitCode::FAILURE;
    }
    match obsbot4linuxd::run(config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("obsbot4windowsd: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("obsbot4windowsd is the Windows daemon; on Unix use obsbot4linuxd");
    std::process::ExitCode::from(2)
}
