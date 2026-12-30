use crate::preview::{PreviewError, PreviewFormat};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaSource, IMFMediaType, IMFSourceReader,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_E_HW_MFT_FAILED_START_STREAMING,
    MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED, MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED,
    MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MFCreateAttributes,
    MFCreateDeviceSource, MFCreateMediaType, MFMediaType_Video, MFVideoFormat_H264,
    MFVideoFormat_MJPG, MFVideoFormat_NV12, MFVideoFormat_RGB32, MFVideoFormat_YUY2,
};
use windows::core::{GUID, PCWSTR};

const MAX_NATIVE_TYPES: u32 = 1024;

pub(crate) fn activate(symbolic_link: &str) -> Result<IMFMediaSource, PreviewError> {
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
    unsafe { MFCreateDeviceSource(&attributes) }.map_err(|error| preview_error(&error))
}

pub(crate) fn preview_error(error: &windows::core::Error) -> PreviewError {
    let hr = error.code();
    if hr == E_ACCESSDENIED {
        return PreviewError::Unavailable(
            "Windows blocked camera access. Open Settings > Privacy & security > Camera and allow desktop apps to use your camera."
                .into(),
        );
    }
    if hr == MF_E_HW_MFT_FAILED_START_STREAMING {
        return PreviewError::Conflict(vec!["another app is using the camera".into()]);
    }
    if hr == MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED {
        return PreviewError::Unavailable(
            "The camera was disconnected or taken over by another app.".into(),
        );
    }
    if hr == MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED {
        return PreviewError::Conflict(vec!["another app took over the camera".into()]);
    }
    PreviewError::Io(format!("Preview failed: {}", error.message()))
}

fn pair(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, (value & 0xffff_ffff) as u32)
}

fn subtype_name(guid: GUID) -> String {
    if guid == MFVideoFormat_MJPG {
        return "MJPG".into();
    }
    if guid == MFVideoFormat_NV12 {
        return "NV12".into();
    }
    if guid == MFVideoFormat_YUY2 {
        return "YUY2".into();
    }
    if guid == MFVideoFormat_H264 {
        return "H264".into();
    }
    if guid == MFVideoFormat_RGB32 {
        return "RGB32".into();
    }
    let bytes = guid.data1.to_le_bytes();
    if bytes.iter().all(|byte| (32..=126).contains(byte)) {
        bytes.iter().map(|&byte| byte as char).collect()
    } else {
        format!("0x{:08X}", guid.data1)
    }
}

pub(crate) fn native_formats(
    reader: &IMFSourceReader,
    stream: u32,
) -> Vec<(PreviewFormat, IMFMediaType)> {
    let mut formats = Vec::new();
    for index in 0..MAX_NATIVE_TYPES {
        let media_type = match unsafe { reader.GetNativeMediaType(stream, index) } {
            Ok(media_type) => media_type,
            Err(_) => break,
        };
        let Ok(format) = native_format(&media_type) else {
            continue;
        };
        if format.media_type == "H264"
            || formats
                .iter()
                .any(|(current, _): &(PreviewFormat, IMFMediaType)| current.key() == format.key())
        {
            continue;
        }
        formats.push((format, media_type));
    }
    formats
}

fn native_format(media_type: &IMFMediaType) -> Result<PreviewFormat, PreviewError> {
    let subtype = unsafe { media_type.GetGUID(&MF_MT_SUBTYPE) }
        .map_err(|_| PreviewError::Unavailable("native preview type has no subtype".into()))?;
    let (width, height) = unsafe { media_type.GetUINT64(&MF_MT_FRAME_SIZE) }
        .map(pair)
        .map_err(|_| PreviewError::Unavailable("native preview type has no size".into()))?;
    let (frame_rate_num, frame_rate_den) = unsafe { media_type.GetUINT64(&MF_MT_FRAME_RATE) }
        .map(pair)
        .map_err(|_| PreviewError::Unavailable("native preview type has no frame rate".into()))?;
    if width == 0 || height == 0 || frame_rate_den == 0 {
        return Err(PreviewError::Unavailable(
            "native preview type is invalid".into(),
        ));
    }
    Ok(PreviewFormat {
        width,
        height,
        frame_rate_num,
        frame_rate_den,
        media_type: subtype_name(subtype),
    })
}

pub(crate) fn choose_default(formats: &[PreviewFormat]) -> String {
    let rank = |format: &PreviewFormat| -> (u8, u8, u8) {
        let size = match (format.width, format.height) {
            (1280, 720) => 0,
            (1920, 1080) => 1,
            (640, 480) => 2,
            (3840, 2160) => 3,
            _ => 4,
        };
        let fps = format.fps();
        let rate = if (fps - 30.0).abs() < 0.5 {
            0
        } else if (fps - 25.0).abs() < 0.5 || (fps - 24.0).abs() < 0.5 {
            1
        } else if (fps - 60.0).abs() < 0.5 {
            2
        } else {
            3
        };
        let codec = match format.media_type.as_str() {
            "NV12" => 0,
            "MJPG" => 1,
            "YUY2" => 2,
            _ => 3,
        };
        (size, rate, codec)
    };
    formats
        .iter()
        .min_by_key(|format| rank(format))
        .map(PreviewFormat::key)
        .unwrap_or_default()
}

pub(crate) fn configure_pipeline(
    reader: &IMFSourceReader,
    stream: u32,
    media_type: &IMFMediaType,
) -> Result<(), PreviewError> {
    unsafe { reader.SetCurrentMediaType(stream, None, media_type) }
        .map_err(|error| preview_error(&error))?;
    let rgb = unsafe {
        MFCreateMediaType().and_then(|rgb| {
            rgb.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            rgb.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            reader.SetCurrentMediaType(stream, None, &rgb)
        })
    };
    rgb.map_err(|error| preview_error(&error))
}
