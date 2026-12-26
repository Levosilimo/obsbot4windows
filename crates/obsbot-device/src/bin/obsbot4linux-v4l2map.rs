#[cfg(unix)]
include!("../v4l2map_main_unix.rs");

#[cfg(not(unix))]
fn main() {
    eprintln!("obsbot4linux-v4l2map is only available on Linux");
    std::process::exit(2);
}
