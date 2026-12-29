// SPDX-License-Identifier: GPL-3.0-or-later

//! The Tiny 2 Lite file-transfer channel for the sleep-background image (`/app/private/maskN.jpg`).
//!
//! The transfer runs on extension-unit selectors outside the framed/short channels: selector 4
//! downloads a stored file and selector 5 uploads one. Each request and answer is one 60-byte
//! block. The block kinds are identified by byte 0:
//!
//! * `1`: reset / idle the channel
//! * `0`: metadata: file length (u32 at offset 1), chunk size (u16 at offset 5), device path
//!   (ASCII from offset 7) for an upload; or the download header for a download
//! * `4`: upload data packet: sequence (u32 at offset 1), CRC-16 at offset 5, chunk length
//!   (u16 at offset 7) and up to 0x33 bytes at offset 9
//! * status answer: channel state at byte 0 (`1` in progress, `2` complete), `done_seq` at
//!   offset 1, file length at offset 5; the metadata block also carries the chunk size and path
//!   from offset 9
//!
//! The checksum is the one's-complement CRC-16/MODBUS over bytes 1..=8+chunk_len of a data
//! packet.

use crate::contract::camera::Result;
use crate::contract::{CameraError, Ctx};
use crate::family::link::Link;
use std::thread::sleep;
use std::time::Duration;

/// The selector of the file-download channel (download metadata and packets).
pub const DOWNLOAD_SELECTOR: u8 = 4;
/// The selector of the file-upload channel (reset, metadata, data packets and status).
pub const UPLOAD_SELECTOR: u8 = 5;
/// The block size of every transfer request and answer.
pub const BLOCK: usize = 60;
/// The payload of one upload data packet.
pub const CHUNK: usize = 0x33;
/// The largest JPEG image the camera accepts for a sleep-background slot.
pub const MAX_IMAGE_BYTES: usize = 0x80000;

/// The firmware path of sleep-background slot `slot` (0..3).
pub fn slot_path(slot: u8) -> Option<String> {
    (slot <= 3).then(|| format!("/app/private/mask{slot}.jpg"))
}

/// The inverted CRC-16/MODBUS of `data` (the table the transfer uses with its final complement).
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for byte in data {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xa001
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// The idle/reset block of a transfer channel.
pub fn reset_frame() -> [u8; BLOCK] {
    let mut frame = [0u8; BLOCK];
    frame[0] = 1;
    frame
}

/// The upload metadata block: file length, chunk size and the device path.
pub fn upload_meta_frame(length: u32, path: &str) -> Option<[u8; BLOCK]> {
    let name = path.as_bytes();
    if name.len() + 1 > 52 {
        return None;
    }
    let mut frame = [0u8; BLOCK];
    frame[0] = 0;
    frame[1..5].copy_from_slice(&length.to_le_bytes());
    frame[5..7].copy_from_slice(&(CHUNK as u16).to_le_bytes());
    frame[7..7 + name.len()].copy_from_slice(name);
    Some(frame)
}

/// One upload data packet for `seq` and `chunk` (at most [`CHUNK`] bytes).
pub fn upload_data_frame(seq: u32, chunk: &[u8]) -> Option<[u8; BLOCK]> {
    if chunk.is_empty() || chunk.len() > CHUNK {
        return None;
    }
    let mut frame = [0u8; BLOCK];
    frame[0] = 4;
    frame[1..5].copy_from_slice(&seq.to_le_bytes());
    frame[7..9].copy_from_slice(&(chunk.len() as u16).to_le_bytes());
    frame[9..9 + chunk.len()].copy_from_slice(chunk);
    let crc = crc16(&frame[1..9 + chunk.len()]);
    frame[5..7].copy_from_slice(&crc.to_le_bytes());
    Some(frame)
}

/// The download metadata block for the device path.
pub fn download_meta_frame(path: &str) -> Option<[u8; BLOCK]> {
    let name = path.as_bytes();
    if name.len() + 1 > 52 {
        return None;
    }
    let mut frame = [0u8; BLOCK];
    frame[0] = 0;
    frame[1..5].copy_from_slice(&0x0360_0600u32.to_le_bytes());
    frame[7..7 + name.len()].copy_from_slice(name);
    Some(frame)
}

/// The status fields of an upload answer: `(state, done_seq, file_len)`.
pub fn upload_status(block: &[u8; BLOCK]) -> (u8, u32, u32) {
    let done = u32::from_le_bytes([block[1], block[2], block[3], block[4]]);
    let len = u32::from_le_bytes([block[5], block[6], block[7], block[8]]);
    (block[0], done, len)
}

/// The total length reported by a download information answer (offset 6, u32).
pub fn download_length(block: &[u8; BLOCK]) -> u32 {
    u32::from_le_bytes([block[6], block[7], block[8], block[9]])
}

fn failed(what: &str) -> CameraError {
    CameraError::Io(format!("file transfer: {what}"))
}

/// Upload `data` to sleep-background slot `slot` (0..3), leaving the channel reset.
pub fn upload(link: &mut Link, slot: u8, data: &[u8], ctx: &Ctx) -> Result<()> {
    let path = slot_path(slot).ok_or_else(|| failed("image slot is 0..3"))?;
    if data.is_empty() || data.len() > MAX_IMAGE_BYTES {
        return Err(failed("image has 1 to 524288 bytes"));
    }
    let reset = reset_frame();
    link.write_back(UPLOAD_SELECTOR, &reset, ctx)?;
    sleep(Duration::from_millis(10));
    let meta = upload_meta_frame(data.len() as u32, &path)
        .ok_or_else(|| failed("device path is too long"))?;
    link.write_back(UPLOAD_SELECTOR, &meta, ctx)?;
    sleep(Duration::from_millis(20));
    let first = link.read(UPLOAD_SELECTOR, ctx)?;
    let (state, _, file_len) = upload_status(&first);
    if !matches!(state, 1 | 2) || file_len as usize != data.len() {
        let _ = link.write_back(UPLOAD_SELECTOR, &reset, ctx);
        return Err(failed(&format!(
            "the camera did not accept the upload header (state {state}, length {file_len})"
        )));
    }
    let mut seq = 1u32;
    for chunk in data.chunks(CHUNK) {
        if seq.is_multiple_of(1000) {
            let _ = link.read(UPLOAD_SELECTOR, ctx);
            sleep(Duration::from_millis(20));
        }
        let frame = upload_data_frame(seq, chunk).ok_or_else(|| failed("invalid upload chunk"))?;
        link.write_back(UPLOAD_SELECTOR, &frame, ctx)?;
        seq += 1;
    }
    let total_seq = seq - 1;
    let mut complete = false;
    for _ in 0..300 {
        let block = link.read(UPLOAD_SELECTOR, ctx)?;
        let (state, done_seq, file_len) = upload_status(&block);
        if state == 2 && done_seq >= total_seq && file_len as usize == data.len() {
            complete = true;
            break;
        }
        if state == 1 && done_seq + 1 < seq {
            let missing = done_seq + 1;
            let offset = ((missing - 1) as usize) * CHUNK;
            if let Some(chunk) = data.get(offset..(offset + CHUNK).min(data.len()))
                && let Some(frame) = upload_data_frame(missing, chunk)
            {
                let _ = link.write_back(UPLOAD_SELECTOR, &frame, ctx);
            }
        }
        sleep(Duration::from_millis(20));
    }
    let _ = link.write_back(UPLOAD_SELECTOR, &reset, ctx);
    if complete {
        Ok(())
    } else {
        Err(failed("the camera did not finish the upload"))
    }
}

/// Download the sleep-background image of slot `slot` (0..3).
pub fn download(link: &mut Link, slot: u8, ctx: &Ctx) -> Result<Vec<u8>> {
    let path = slot_path(slot).ok_or_else(|| failed("image slot is 0..3"))?;
    let reset = reset_frame();
    link.write_back(DOWNLOAD_SELECTOR, &reset, ctx)?;
    sleep(Duration::from_millis(50));
    let meta = download_meta_frame(&path).ok_or_else(|| failed("device path is too long"))?;
    link.write_back(DOWNLOAD_SELECTOR, &meta, ctx)?;
    sleep(Duration::from_millis(150));
    let info = link.read(DOWNLOAD_SELECTOR, ctx)?;
    if info[0] != 1 || info[1] != 1 {
        let _ = link.write_back(DOWNLOAD_SELECTOR, &reset, ctx);
        return Err(failed(&format!(
            "the image does not exist (info {}, state {})",
            info[0], info[1]
        )));
    }
    let total = download_length(&info) as usize;
    if total == 0 || total > MAX_IMAGE_BYTES {
        let _ = link.write_back(DOWNLOAD_SELECTOR, &reset, ctx);
        return Err(failed(&format!("the image length {total} is out of range")));
    }
    let mut data = Vec::with_capacity(total);
    let mut seq = 1u32;
    let mut errors = 0u32;
    while data.len() < total {
        sleep(Duration::from_millis(20));
        let block = match link.read(DOWNLOAD_SELECTOR, ctx) {
            Ok(block) => block,
            Err(error) => {
                errors += 1;
                if errors >= 7 {
                    let _ = link.write_back(DOWNLOAD_SELECTOR, &reset, ctx);
                    return Err(error);
                }
                continue;
            }
        };
        if block[0] != 2 {
            if block[0] == 3 {
                continue;
            }
            errors += 1;
            if errors >= 7 {
                let _ = link.write_back(DOWNLOAD_SELECTOR, &reset, ctx);
                return Err(failed("unexpected download packet"));
            }
            continue;
        }
        errors = 0;
        let packet_seq = u32::from_le_bytes([block[1], block[2], block[3], block[4]]);
        let len = u16::from_le_bytes([block[7], block[8]]) as usize;
        if len > CHUNK || 9 + len > BLOCK {
            let _ = link.write_back(DOWNLOAD_SELECTOR, &reset, ctx);
            return Err(failed("download packet is too long"));
        }
        if packet_seq != seq {
            let mut ack = [0u8; BLOCK];
            ack[0] = 3;
            ack[1..5].copy_from_slice(&seq.to_le_bytes());
            let _ = link.write_back(DOWNLOAD_SELECTOR, &ack, ctx);
            continue;
        }
        data.extend_from_slice(&block[9..9 + len]);
        seq += 1;
    }
    let _ = link.write_back(DOWNLOAD_SELECTOR, &reset, ctx);
    data.truncate(total);
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_and_meta_frames() {
        assert_eq!(slot_path(0).as_deref(), Some("/app/private/mask0.jpg"));
        assert_eq!(slot_path(3).as_deref(), Some("/app/private/mask3.jpg"));
        assert_eq!(slot_path(4), None);
        let meta = upload_meta_frame(633, "/app/private/mask0.jpg").unwrap();
        assert_eq!(meta[0], 0);
        assert_eq!(
            u32::from_le_bytes([meta[1], meta[2], meta[3], meta[4]]),
            633
        );
        assert_eq!(u16::from_le_bytes([meta[5], meta[6]]), 0x33);
        assert_eq!(&meta[7..29], b"/app/private/mask0.jpg");
        assert!(upload_meta_frame(1, &"x".repeat(52)).is_none());
        assert_eq!(reset_frame()[0], 1);
        let download = download_meta_frame("/app/private/mask0.jpg").unwrap();
        assert_eq!(&download[1..5], &0x0360_0600u32.to_le_bytes());
        assert_eq!(&download[7..29], b"/app/private/mask0.jpg");
    }

    #[test]
    fn crc_and_data_frames() {
        // The transfer's checksum is the inverted CRC-16/MODBUS of the selected bytes.
        assert_eq!(crc16(b"123456789"), !0x4b37);
        let frame = upload_data_frame(1, b"hello").unwrap();
        assert_eq!(frame[0], 4);
        assert_eq!(
            u32::from_le_bytes([frame[1], frame[2], frame[3], frame[4]]),
            1
        );
        assert_eq!(u16::from_le_bytes([frame[7], frame[8]]), 5);
        assert_eq!(&frame[9..14], b"hello");
        let crc = u16::from_le_bytes([frame[5], frame[6]]);
        let mut check = frame;
        check[5..7].fill(0);
        assert_eq!(crc, crc16(&check[1..14]));
        assert!(upload_data_frame(0, &[]).is_none());
        assert!(upload_data_frame(0, &[0u8; CHUNK + 1]).is_none());
    }

    #[test]
    fn status_and_length() {
        let mut block = [0u8; BLOCK];
        block[0] = 1;
        block[1..5].copy_from_slice(&13u32.to_le_bytes());
        block[5..9].copy_from_slice(&633u32.to_le_bytes());
        assert_eq!(upload_status(&block), (1, 13, 633));
        let mut info = [0u8; BLOCK];
        info[0] = 1;
        info[1] = 1;
        info[6..10].copy_from_slice(&633u32.to_le_bytes());
        assert_eq!(download_length(&info), 633);
    }
}
