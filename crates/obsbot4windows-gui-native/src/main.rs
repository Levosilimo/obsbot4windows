fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let light = if arguments.iter().any(|argument| argument == "--light") {
        Some(false)
    } else if arguments.iter().any(|argument| argument == "--dark") {
        Some(true)
    } else {
        None
    };
    let preview_enabled = !arguments.iter().any(|argument| argument == "--no-preview");
    let minimized = arguments.iter().any(|argument| argument == "--minimized");
    #[cfg(windows)]
    {
        let fake = obsbot4windows_gui_bridge::parse_fake_args(&arguments)
            .unwrap_or_else(|message| panic!("{message}"));
        let endpoint = obsbot_proto::ipc::endpoint_path().unwrap_or_default();
        obsbot4windows_gui_native::run_app(light, preview_enabled, endpoint, fake, minimized);
    }
    #[cfg(not(windows))]
    {
        obsbot4windows_gui_native::run_app(
            light,
            preview_enabled,
            std::path::PathBuf::new(),
            None,
            minimized,
        );
    }
}
