#[derive(Clone, Debug, Default)]
pub struct PreviewData {
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
    pub seq: u64,
    pub error: Option<String>,
    pub format: Option<String>,
    pub enabled: bool,
}

impl PreviewData {
    pub fn has_frame(&self) -> bool {
        !self.pixels.is_empty() && self.size.0 > 0 && self.size.1 > 0
    }

    pub fn format_line(&self) -> String {
        self.format
            .clone()
            .unwrap_or_else(|| "640×480 · 30 fps · YUY2".into())
    }
}

#[cfg(test)]
mod tests {
    use super::PreviewData;

    #[test]
    fn native_ui_preview_reports_frame_and_format() {
        let mut preview = PreviewData::default();
        assert!(!preview.has_frame());
        assert_eq!(preview.format_line(), "640×480 · 30 fps · YUY2");
        preview.pixels = vec![1, 2, 3, 4];
        preview.size = (1, 1);
        preview.format = Some("640×480 · 30 fps · YUY2".into());
        assert!(preview.has_frame());
        assert_eq!(preview.format_line(), "640×480 · 30 fps · YUY2");
    }
}
