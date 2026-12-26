#[cfg(unix)]
include!("lib_unix.rs");

#[cfg(not(unix))]
pub fn run(
    args: &[std::ffi::OsString],
    _socket: Option<std::path::PathBuf>,
    _exit_on_signal: bool,
    _out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> u8 {
    let name = args
        .first()
        .and_then(|arg| arg.to_str())
        .unwrap_or("obsbot4linux");
    let _ = writeln!(
        err,
        "{name}: the Windows command line is not implemented yet"
    );
    1
}
