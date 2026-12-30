use crate::preview::types::{PreviewError, PreviewFormat, PreviewFrame, WindowsPreviewSource};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

pub struct MockPreviewSource {
    format: PreviewFormat,
    requested: String,
    counter: u64,
    frame_interval: Duration,
}

impl MockPreviewSource {
    pub fn new() -> Self {
        MockPreviewSource {
            format: PreviewFormat::default(),
            requested: String::new(),
            counter: 0,
            frame_interval: Duration::from_millis(33),
        }
    }

    fn make_frame(&self) -> PreviewFrame {
        let width = self.format.width as usize;
        let height = self.format.height as usize;
        let shift = (self.counter * 4) as usize;
        let mut rgba = vec![0u8; width * height * 4];
        for row in 0..height {
            for column in 0..width {
                let target = (row * width + column) * 4;
                rgba[target] = ((column + shift) % 256) as u8;
                rgba[target + 1] = ((row + shift / 2) % 256) as u8;
                rgba[target + 2] = (((column + row) / 4 + self.counter as usize * 2) % 256) as u8;
                rgba[target + 3] = 255;
            }
        }
        PreviewFrame {
            width: self.format.width,
            height: self.format.height,
            rgba,
        }
    }
}

impl Default for MockPreviewSource {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsPreviewSource for MockPreviewSource {
    fn open(&mut self) -> Result<PreviewFormat, PreviewError> {
        Ok(self.format.clone())
    }

    fn read_frame(&mut self, cancel: &AtomicBool) -> Result<Option<PreviewFrame>, PreviewError> {
        if cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }
        thread::sleep(self.frame_interval);
        if cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }
        self.counter += 1;
        Ok(Some(self.make_frame()))
    }

    fn close(&mut self) {}

    fn set_requested_format(&mut self, key: &str) {
        self.requested = key.to_string();
    }

    fn available_formats(&self) -> Vec<PreviewFormat> {
        vec![self.format.clone()]
    }

    fn default_format_key(&self) -> String {
        self.format.key()
    }
}
