mod convert;
mod format;
mod reader;

use crate::preview::{PreviewError, PreviewFormat, PreviewFrame, WindowsPreviewSource};
use crate::windows::mf::MfSession;
use crate::windows_bus;
use convert::{FrameGeometry, copy_frame, read_geometry};
use format::{activate, choose_default, configure_pipeline, native_formats};
use obsbot_device::contract::Bus;
use reader::Reader;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Media::MediaFoundation::{IMFMediaSource, MF_SOURCE_READER_FIRST_VIDEO_STREAM};

pub struct MfPreviewSource {
    session: Option<MfSession>,
    source: Option<IMFMediaSource>,
    reader: Option<Reader>,
    format: Option<PreviewFormat>,
    formats: Vec<PreviewFormat>,
    default_format_key: String,
    requested_format: String,
    width: u32,
    height: u32,
}

unsafe impl Send for MfPreviewSource {}

impl MfPreviewSource {
    pub fn new() -> Self {
        MfPreviewSource {
            session: None,
            source: None,
            reader: None,
            format: None,
            formats: Vec::new(),
            default_format_key: String::new(),
            requested_format: String::new(),
            width: 0,
            height: 0,
        }
    }

    fn open_device(&mut self) -> Result<PreviewFormat, PreviewError> {
        self.close();
        let session = MfSession::start().map_err(|error| {
            PreviewError::Unavailable(format!("Media Foundation startup failed: {error}"))
        })?;
        let bus = windows_bus();
        let found = bus.scan();
        let link = found
            .iter()
            .find(|device| device.model.is_some())
            .and_then(|device| device.video_node.clone())
            .ok_or_else(|| {
                PreviewError::Unavailable("OBSBOT Tiny 2 Lite camera not found".into())
            })?;
        let source = activate(&link)?;
        let reader = Reader::open(&source)?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let natives = native_formats(reader.raw(), stream);
        if natives.is_empty() {
            let _ = unsafe { source.Shutdown() };
            return Err(PreviewError::Unavailable(
                "the camera offers no supported preview formats".into(),
            ));
        }
        let formats: Vec<PreviewFormat> =
            natives.iter().map(|(format, _)| format.clone()).collect();
        let default_key = choose_default(&formats);
        self.default_format_key = default_key.clone();
        let (selected_format, selected_type) = if !self.requested_format.is_empty()
            && let Some((format, media_type)) = natives
                .iter()
                .find(|(format, _)| format.key() == self.requested_format)
        {
            (format.clone(), media_type.clone())
        } else if let Some((format, media_type)) = natives
            .iter()
            .find(|(format, _)| format.key() == default_key)
            .or_else(|| natives.first())
        {
            (format.clone(), media_type.clone())
        } else {
            let _ = unsafe { source.Shutdown() };
            return Err(PreviewError::Unavailable(
                "the camera offers no usable preview formats".into(),
            ));
        };
        if let Err(error) = configure_pipeline(reader.raw(), stream, &selected_type) {
            let _ = unsafe { source.Shutdown() };
            return Err(error);
        }
        self.formats = formats;
        self.session = Some(session);
        self.source = Some(source);
        self.reader = Some(reader);
        self.format = Some(selected_format.clone());
        self.width = selected_format.width;
        self.height = selected_format.height;
        Ok(selected_format)
    }
}

impl Default for MfPreviewSource {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MfPreviewSource {
    fn drop(&mut self) {
        self.close();
    }
}

impl WindowsPreviewSource for MfPreviewSource {
    fn open(&mut self) -> Result<PreviewFormat, PreviewError> {
        self.open_device()
    }

    fn read_frame(&mut self, cancel: &AtomicBool) -> Result<Option<PreviewFrame>, PreviewError> {
        if cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let Some(reader) = self.reader.as_ref() else {
            return Err(PreviewError::Unavailable(
                "preview source is not open".into(),
            ));
        };
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let mut geometry = read_geometry(reader.raw()).unwrap_or(FrameGeometry {
            width: self.width,
            height: self.height,
        });
        loop {
            let Some(outcome) = reader.read(stream, cancel)? else {
                return Ok(None);
            };
            if outcome.media_type_changed
                && let Some(next) = read_geometry(reader.raw())
            {
                self.width = next.width;
                self.height = next.height;
                geometry = next;
            }
            let Some(sample) = outcome.sample else {
                continue;
            };
            if let Some(frame) = copy_frame(&sample, &geometry)? {
                return Ok(Some(frame));
            }
        }
    }

    fn close(&mut self) {
        if let Some(mut reader) = self.reader.take() {
            reader.close();
        }
        if let Some(source) = self.source.take() {
            let _ = unsafe { source.Shutdown() };
        }
        self.session.take();
        self.format = None;
        self.formats.clear();
        self.default_format_key.clear();
        self.width = 0;
        self.height = 0;
    }

    fn set_requested_format(&mut self, key: &str) {
        self.requested_format = key.to_string();
    }

    fn available_formats(&self) -> Vec<PreviewFormat> {
        self.formats.clone()
    }

    fn default_format_key(&self) -> String {
        self.default_format_key.clone()
    }
}
