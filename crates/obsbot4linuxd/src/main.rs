#[cfg(unix)]
include!("main_unix.rs");

#[cfg(not(unix))]
fn main() {
    eprintln!("obsbot4linuxd: the Windows daemon is not implemented yet");
    std::process::exit(1);
}
