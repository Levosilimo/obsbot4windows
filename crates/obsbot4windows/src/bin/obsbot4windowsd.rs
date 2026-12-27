#[cfg(windows)]
fn main() -> std::process::ExitCode {
    obsbot4linuxd::windows_main("obsbot4windowsd")
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("obsbot4windowsd is the Windows daemon; on Unix use obsbot4linuxd");
    std::process::ExitCode::from(2)
}
