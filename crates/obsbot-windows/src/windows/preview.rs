use crate::preview::frame::{nv12_to_rgba, yuy2_to_rgba};
use crate::preview::{PreviewError, PreviewFormat, PreviewFrame, WindowsPreviewSource};
use crate::windows::mf::MfSession;
use crate::windows_bus;
use obsbot_device::contract::Bus;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaSource, IMFSourceReader, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_SUBTYPE, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM,
    MFCreateAttributes, MFCreateDeviceSource, MFCreateSourceReaderFromMediaSource,
    MFVideoFormat_NV12, MFVideoFormat_YUY2,
};
use windows::core::{GUID, PCWSTR};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decoder {
    Yuy2,
    Nv12,
}

pub struct MfPreviewSource {
    session: Option<MfSession>,
    source: Option<IMFMediaSource>,
    reader: Option<IMFSourceReader>,
    decoder: Option<Decoder>,
    format: Option<PreviewFormat>,
}

unsafe impl Send for MfPreviewSource {}

impl MfPreviewSource {
    pub fn new() -> Self {
        MfPreviewSource {
            session: None,
            source: None,
            reader: None,
            decoder: None,
            format: None,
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
        let reader =
            unsafe { MFCreateSourceReaderFromMediaSource(&source, None::<&IMFAttributes>) }
                .map_err(|error| {
                    PreviewError::Unavailable(format!(
                        "creating the Media Foundation source reader: {error}"
                    ))
                })?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let mut chosen: Option<(u8, IMFMediaTypeCandidate)> = None;
        let mut index = 0u32;
        loop {
            let media_type = match unsafe { reader.GetNativeMediaType(stream, index) } {
                Ok(media_type) => media_type,
                Err(_) => break,
            };
            if let Ok(candidate) = candidate(&media_type) {
                let better = chosen.as_ref().is_none_or(|(priority, current)| {
                    candidate.rank < *priority
                        || (candidate.rank == *priority && candidate.area < current.area)
                });
                if better {
                    let priority = candidate.rank;
                    chosen = Some((priority, candidate));
                }
            }
            index += 1;
        }
        let (_, selected) = chosen.ok_or_else(|| {
            PreviewError::Unavailable("no YUY2 or NV12 preview media type is offered".into())
        })?;
        unsafe { reader.SetCurrentMediaType(stream, None, &selected.media_type) }.map_err(
            |error| PreviewError::Unavailable(format!("selecting the preview media type: {error}")),
        )?;
        let current = unsafe { reader.GetCurrentMediaType(stream) }.map_err(|error| {
            PreviewError::Unavailable(format!("reading the negotiated media type: {error}"))
        })?;
        let format = format_from(&current)?;
        let subtype = unsafe { current.GetGUID(&MF_MT_SUBTYPE) }.map_err(|error| {
            PreviewError::Unavailable(format!("reading the negotiated subtype: {error}"))
        })?;
        let decoder = match subtype {
            guid if guid == MFVideoFormat_YUY2 => Decoder::Yuy2,
            guid if guid == MFVideoFormat_NV12 => Decoder::Nv12,
            _ => {
                return Err(PreviewError::Unavailable(
                    "the camera negotiated an unsupported preview subtype".into(),
                ));
            }
        };
        self.session = Some(session);
        self.source = Some(source);
        self.reader = Some(reader);
        self.decoder = Some(decoder);
        self.format = Some(format.clone());
        Ok(format)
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

struct IMFMediaTypeCandidate {
    media_type: windows::Win32::Media::MediaFoundation::IMFMediaType,
    rank: u8,
    area: u64,
}

fn activate(symbolic_link: &str) -> Result<IMFMediaSource, PreviewError> {
    let mut attributes: Option<IMFAttributes> = None;
    unsafe { MFCreateAttributes(&mut attributes, 2) }.map_err(|error| {
        PreviewError::Unavailable(format!("Media Foundation attributes: {error}"))
    })?;
    let attributes = attributes.ok_or_else(|| {
        PreviewError::Unavailable("Media Foundation returned no attributes".into())
    })?;
    unsafe {
        attributes.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )
    }
    .map_err(|error| PreviewError::Unavailable(format!("Media Foundation source type: {error}")))?;
    let wide: Vec<u16> = symbolic_link
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        attributes.SetString(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
            PCWSTR::from_raw(wide.as_ptr()),
        )
    }
    .map_err(|error| {
        PreviewError::Unavailable(format!("Media Foundation symbolic link: {error}"))
    })?;
    unsafe { MFCreateDeviceSource(&attributes) }.map_err(|error| {
        PreviewError::Unavailable(format!(
            "opening the Media Foundation camera source: {error}"
        ))
    })
}

fn pair(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, (value & 0xffff_ffff) as u32)
}

fn subtype_name(guid: GUID) -> &'static str {
    if guid == MFVideoFormat_YUY2 {
        "YUY2"
    } else if guid == MFVideoFormat_NV12 {
        "NV12"
    } else {
        "UNKNOWN"
    }
}

fn format_from(
    media_type: &windows::Win32::Media::MediaFoundation::IMFMediaType,
) -> Result<PreviewFormat, PreviewError> {
    let subtype = unsafe { media_type.GetGUID(&MF_MT_SUBTYPE) }.map_err(|error| {
        PreviewError::Unavailable(format!("reading the preview subtype: {error}"))
    })?;
    let name = subtype_name(subtype);
    if name == "UNKNOWN" {
        return Err(PreviewError::Unavailable(
            "the negotiated preview subtype is unsupported".into(),
        ));
    }
    let size = unsafe { media_type.GetUINT64(&MF_MT_FRAME_SIZE as *const GUID) }
        .map(pair)
        .ok();
    let rate = unsafe { media_type.GetUINT64(&MF_MT_FRAME_RATE as *const GUID) }
        .map(pair)
        .ok();
    let (width, height) = size.ok_or_else(|| {
        PreviewError::Unavailable("the negotiated preview media type has no frame size".into())
    })?;
    let (frame_rate_num, frame_rate_den) = rate.ok_or_else(|| {
        PreviewError::Unavailable("the negotiated preview media type has no frame rate".into())
    })?;
    if width == 0 || height == 0 || frame_rate_den == 0 {
        return Err(PreviewError::Unavailable(
            "the negotiated preview media type is invalid".into(),
        ));
    }
    Ok(PreviewFormat {
        width,
        height,
        frame_rate_num,
        frame_rate_den,
        media_type: name.to_string(),
    })
}

fn candidate(
    media_type: &windows::Win32::Media::MediaFoundation::IMFMediaType,
) -> Result<IMFMediaTypeCandidate, PreviewError> {
    let subtype = unsafe { media_type.GetGUID(&MF_MT_SUBTYPE) }
        .map_err(|_| PreviewError::Unavailable("native preview type has no subtype".into()))?;
    let decoder = if subtype == MFVideoFormat_YUY2 {
        Decoder::Yuy2
    } else if subtype == MFVideoFormat_NV12 {
        Decoder::Nv12
    } else {
        return Err(PreviewError::Unavailable(
            "unsupported native preview subtype".into(),
        ));
    };
    let (width, height) = unsafe { media_type.GetUINT64(&MF_MT_FRAME_SIZE as *const GUID) }
        .map(pair)
        .map_err(|_| PreviewError::Unavailable("native preview type has no size".into()))?;
    let (num, den) = unsafe { media_type.GetUINT64(&MF_MT_FRAME_RATE as *const GUID) }
        .map(pair)
        .map_err(|_| PreviewError::Unavailable("native preview type has no frame rate".into()))?;
    let fps = num.checked_div(den).unwrap_or(0);
    let rank = match (decoder, width, height, fps) {
        (Decoder::Yuy2, 640, 480, 30) => 0,
        (Decoder::Nv12, 1280, 720, 30) => 1,
        (_, _, _, 30) => 2,
        _ => 3,
    };
    Ok(IMFMediaTypeCandidate {
        media_type: media_type.clone(),
        rank,
        area: u64::from(width) * u64::from(height),
    })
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
        let format = self
            .format
            .clone()
            .ok_or_else(|| PreviewError::Unavailable("preview format is missing".into()))?;
        let decoder = self
            .decoder
            .ok_or_else(|| PreviewError::Unavailable("preview decoder is missing".into()))?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let mut actual_stream = 0u32;
        let mut flags = 0u32;
        let mut timestamp = 0i64;
        let mut sample = None;
        if let Err(error) = unsafe {
            reader.ReadSample(
                stream,
                0,
                Some(&mut actual_stream),
                Some(&mut flags),
                Some(&mut timestamp),
                Some(&mut sample),
            )
        } {
            if cancel.load(Ordering::SeqCst) {
                return Ok(None);
            }
            return Err(PreviewError::Io(format!(
                "Media Foundation read failed: {error}"
            )));
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            return Err(PreviewError::Unavailable("the camera stream ended".into()));
        }
        let Some(sample) = sample else {
            return Ok(None);
        };
        let buffer = unsafe { sample.ConvertToContiguousBuffer() }.map_err(|error| {
            PreviewError::Io(format!("reading the Media Foundation sample: {error}"))
        })?;
        let mut pointer = ptr::null_mut();
        let mut max_length = 0u32;
        let mut current_length = 0u32;
        unsafe {
            buffer.Lock(
                &mut pointer,
                Some(&mut max_length),
                Some(&mut current_length),
            )
        }
        .map_err(|error| PreviewError::Io(format!("locking the preview sample: {error}")))?;
        let bytes = if pointer.is_null() || current_length == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(pointer, current_length as usize) }.to_vec()
        };
        let _ = unsafe { buffer.Unlock() };
        let width = format.width as usize;
        let height = format.height as usize;
        let rgba = match decoder {
            Decoder::Yuy2 => yuy2_to_rgba(&bytes, width, height)?,
            Decoder::Nv12 => nv12_to_rgba(&bytes, width, height)?,
        };
        Ok(Some(PreviewFrame {
            width: format.width,
            height: format.height,
            rgba,
        }))
    }

    fn close(&mut self) {
        self.reader.take();
        if let Some(source) = self.source.take() {
            let _ = unsafe { source.Shutdown() };
        }
        self.session.take();
        self.decoder = None;
        self.format = None;
    }
}
