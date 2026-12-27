#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    obsbot4windows_gui_lib::run();
    #[cfg(not(windows))]
    {
        eprintln!("OBSBot4Windows desktop app is Windows-only");
        std::process::exit(2);
    }
}
