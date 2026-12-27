#[cfg(unix)]
include!("main_unix.rs");

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    obsbot4linuxd::windows_main("obsbot4linuxd")
}
