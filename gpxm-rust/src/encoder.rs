use miniz_oxide::deflate::compress_to_vec;

use crate::checksum::crc32;
use crate::cleaner::clean_gpx;
use crate::delta::{encode_track, parse_gpx};
use crate::error::{GpxmError, Result};
use crate::header::{Header, DEFAULT_FLAGS, HEADER_SIZE, MAX_UINT32, VERSION_1, VERSION_2};
use crate::options::Options;

pub const DEFAULT_LEVEL: u32 = 6;

pub fn encode(gpx_bytes: &[u8], level: u32, opts: &Options) -> Result<Vec<u8>> {
    assert_valid_level(level)?;
    let cleaned;
    let payload_input = if opts.should_clean() {
        cleaned = clean_gpx(gpx_bytes, opts)?;
        cleaned.as_slice()
    } else {
        gpx_bytes
    };
    compress_and_pack(payload_input, level, VERSION_1, DEFAULT_FLAGS)
}

pub fn encode_v2(gpx_bytes: &[u8], level: u32, include_sensors: bool) -> Result<Vec<u8>> {
    assert_valid_level(level)?;
    let xml = std::str::from_utf8(gpx_bytes)
        .map_err(|_| GpxmError::InvalidFormat("input GPX is not valid UTF-8".to_string()))?;
    let track = parse_gpx(xml)?;
    let (delta_payload, flags) = encode_track(&track, include_sensors);
    compress_and_pack(&delta_payload, level, VERSION_2, flags)
}

fn compress_and_pack(payload_input: &[u8], level: u32, version: u8, flags: u8) -> Result<Vec<u8>> {
    if payload_input.len() > MAX_UINT32 {
        return Err(GpxmError::InvalidFormat(
            "input data exceeds maximum supported size".to_string(),
        ));
    }
    let compressed = compress_to_vec(payload_input, level as u8);
    if compressed.len() > MAX_UINT32 {
        return Err(GpxmError::InvalidFormat(
            "compressed payload exceeds maximum supported size".to_string(),
        ));
    }
    let checksum = crc32(payload_input);
    let header = Header::new(
        payload_input.len() as u32,
        compressed.len() as u32,
        checksum,
        version,
        flags,
    )?;
    let mut out = Vec::with_capacity(HEADER_SIZE + compressed.len());
    out.extend_from_slice(&header.to_binary());
    out.extend_from_slice(&compressed);
    Ok(out)
}

fn assert_valid_level(level: u32) -> Result<()> {
    if level > 9 {
        return Err(GpxmError::InvalidFormat(
            "compression level must be between 0 and 9".to_string(),
        ));
    }
    Ok(())
}