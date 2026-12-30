use super::reader::Sample;
use crate::preview::{PreviewError, PreviewFrame};
use std::ptr;
use windows::Win32::Media::MediaFoundation::{
    IMFSourceReader, MF_MT_FRAME_SIZE, MF_MT_SUBTYPE, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MFVideoFormat_RGB32,
};

pub(crate) struct FrameGeometry {
    pub(crate) width: u32,
    pub(crate) height: u32,
}

pub(crate) fn read_geometry(reader: &IMFSourceReader) -> Option<FrameGeometry> {
    let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    let current = unsafe { reader.GetCurrentMediaType(stream) }.ok()?;
    let size = unsafe { current.GetUINT64(&MF_MT_FRAME_SIZE) }.ok()?;
    let width = (size >> 32) as u32;
    let height = size as u32;
    if width == 0 || height == 0 {
        return None;
    }
    let subtype = unsafe { current.GetGUID(&MF_MT_SUBTYPE) }.ok()?;
    if subtype != MFVideoFormat_RGB32 {
        return None;
    }
    Some(FrameGeometry { width, height })
}

pub(crate) fn copy_frame(
    sample: &Sample,
    geometry: &FrameGeometry,
) -> Result<Option<PreviewFrame>, PreviewError> {
    let width = geometry.width as usize;
    let height = geometry.height as usize;
    let bytes_expected = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| PreviewError::Unavailable("preview frame size overflowed".into()))?;
    let buffer = unsafe { sample.0.ConvertToContiguousBuffer() }.map_err(|error| {
        PreviewError::Io(format!("reading the Media Foundation sample: {error}"))
    })?;
    let mut pointer: *mut u8 = ptr::null_mut();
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
    if pointer.is_null() || (current_length as usize) < bytes_expected {
        let _ = unsafe { buffer.Unlock() };
        return Ok(None);
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer, bytes_expected) };
    let mut rgba = vec![0u8; bytes_expected];
    let (sources, _) = bytes.as_chunks::<4>();
    let (destinations, _) = rgba.as_chunks_mut::<4>();
    for (destination, source) in destinations.iter_mut().zip(sources) {
        destination[0] = source[2];
        destination[1] = source[1];
        destination[2] = source[0];
        destination[3] = 255;
    }
    let _ = unsafe { buffer.Unlock() };
    Ok(Some(PreviewFrame {
        width: geometry.width,
        height: geometry.height,
        rgba,
    }))
}
