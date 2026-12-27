fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let light = arguments.iter().any(|argument| argument == "--light");
    let preview_enabled = !arguments.iter().any(|argument| argument == "--no-preview");
    obsbot4windows_gui_native::run(light, preview_enabled);
}
