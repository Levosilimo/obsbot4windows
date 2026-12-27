use std::path::PathBuf;

pub trait Host {
    fn apply_theme(&mut self, dark: bool);
    fn start_preview(&mut self, confirmed: bool);
    fn stop_preview(&mut self);
    fn snapshot_preview(&mut self);
    fn request_redraw(&mut self);
    fn clipboard_text(&self) -> Option<String>;
    fn set_clipboard_text(&mut self, text: &str);
    fn choose_file(&mut self) -> Option<PathBuf>;
    fn save_file(&mut self) -> Option<PathBuf>;
}
