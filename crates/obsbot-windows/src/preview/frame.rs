use crate::preview::types::{PreviewError, PreviewFrame, PreviewSnapshot};
use std::io::Write;
use std::path::Path;

pub fn encode_png(frame: &PreviewFrame) -> Result<Vec<u8>, PreviewError> {
    let expected = frame.width as usize * frame.height as usize * 4;
    if frame.rgba.len() != expected {
        return Err(PreviewError::Io(format!(
            "preview frame has {} bytes, expected {expected}",
            frame.rgba.len()
        )));
    }
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, frame.width, frame.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder
            .write_header()
            .map_err(|error| PreviewError::Io(format!("encoding PNG header: {error}")))?;
        writer
            .write_image_data(&frame.rgba)
            .map_err(|error| PreviewError::Io(format!("encoding PNG frame: {error}")))?;
    }
    Ok(output)
}

pub fn write_snapshot(
    directory: &Path,
    frame: &PreviewFrame,
    epoch_ms: u128,
) -> Result<PreviewSnapshot, PreviewError> {
    std::fs::create_dir_all(directory)?;
    let png = encode_png(frame)?;
    let base = format!("snapshot-{epoch_ms:013}.png");
    let mut index = 0u32;
    loop {
        let name = if index == 0 {
            base.clone()
        } else {
            format!("snapshot-{epoch_ms:013}-{index}.png")
        };
        let path = directory.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                file.write_all(&png)?;
                file.sync_all()?;
                return Ok(PreviewSnapshot {
                    path,
                    width: frame.width,
                    height: frame.height,
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                index += 1;
            }
            Err(error) => return Err(PreviewError::Io(error.to_string())),
        }
    }
}

#[cfg(any(windows, test))]
pub(crate) fn yuy2_to_rgba(
    data: &[u8],
    width: usize,
    height: usize,
) -> Result<Vec<u8>, PreviewError> {
    if !width.is_multiple_of(2) {
        return Err(PreviewError::Unavailable("odd YUY2 frame width".into()));
    }
    let expected = width * height * 2;
    if data.len() < expected {
        return Err(PreviewError::Unavailable(format!(
            "YUY2 frame has {} bytes, expected {expected}",
            data.len()
        )));
    }
    let mut rgba = vec![0u8; width * height * 4];
    for row in 0..height {
        let src_row = &data[row * width * 2..(row + 1) * width * 2];
        let dst_row = &mut rgba[row * width * 4..(row + 1) * width * 4];
        for pair in 0..width / 2 {
            let y0 = i32::from(src_row[pair * 4]);
            let u = i32::from(src_row[pair * 4 + 1]) - 128;
            let y1 = i32::from(src_row[pair * 4 + 2]);
            let v = i32::from(src_row[pair * 4 + 3]) - 128;
            for (offset, value) in [(0usize, y0), (4usize, y1)] {
                let c = value - 16;
                let r = ((298 * c + 409 * v + 128) >> 8).clamp(0, 255) as u8;
                let g = ((298 * c - 100 * u - 208 * v + 128) >> 8).clamp(0, 255) as u8;
                let b = ((298 * c + 516 * u + 128) >> 8).clamp(0, 255) as u8;
                let target = pair * 8 + offset;
                dst_row[target] = r;
                dst_row[target + 1] = g;
                dst_row[target + 2] = b;
                dst_row[target + 3] = 255;
            }
        }
    }
    Ok(rgba)
}

#[cfg(any(windows, test))]
pub(crate) fn nv12_to_rgba(
    data: &[u8],
    width: usize,
    height: usize,
) -> Result<Vec<u8>, PreviewError> {
    if !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        return Err(PreviewError::Unavailable("odd NV12 frame size".into()));
    }
    let y_size = width * height;
    let expected = y_size + y_size / 2;
    if data.len() < expected {
        return Err(PreviewError::Unavailable(format!(
            "NV12 frame has {} bytes, expected {expected}",
            data.len()
        )));
    }
    let mut rgba = vec![0u8; width * height * 4];
    let uv_plane = &data[y_size..];
    for row in 0..height {
        for column in 0..width {
            let y = i32::from(data[row * width + column]);
            let uv_index = (row / 2) * width + (column / 2) * 2;
            let u = i32::from(uv_plane[uv_index]) - 128;
            let v = i32::from(uv_plane[uv_index + 1]) - 128;
            let c = y - 16;
            let r = ((298 * c + 409 * v + 128) >> 8).clamp(0, 255) as u8;
            let g = ((298 * c - 100 * u - 208 * v + 128) >> 8).clamp(0, 255) as u8;
            let b = ((298 * c + 516 * u + 128) >> 8).clamp(0, 255) as u8;
            let target = (row * width + column) * 4;
            rgba[target] = r;
            rgba[target + 1] = g;
            rgba[target + 2] = b;
            rgba[target + 3] = 255;
        }
    }
    Ok(rgba)
}
