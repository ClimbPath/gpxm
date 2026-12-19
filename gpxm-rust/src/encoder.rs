use miniz_oxide::deflate::compress_to_vec;

use crate::checksum::crc32;
use crate::delta::{encode_track_with_options, parse_gpx};
use crate::error::{GpxmError, Result};
use crate::header::{Header, DEFAULT_FLAGS, VERSION_1, VERSION_2};
use crate::options::Options;

pub const DEFAULT_LEVEL: u32 = 6;

pub fn encode(gpx_data: &[u8], level: u32) -> Result<Vec<u8>> {
    validate_level(level)?;
    compress_and_pack(gpx_data, level, VERSION_1, DEFAULT_FLAGS)
}

pub fn encode_v2(gpx_data: &[u8], level: u32, include_sensors: bool) -> Result<Vec<u8>> {
    let mut opts = Options::preserve();
    opts.include_sensors = include_sensors;
    encode_v2_with_options(gpx_data, level, &opts)
}

pub fn encode_v2_with_options(gpx_data: &[u8], level: u32, options: &Options) -> Result<Vec<u8>> {
    validate_level(level)?;
    let track = parse_gpx(gpx_data)?;
    let (payload, flags) = encode_track_with_options(&track, options);
    compress_and_pack(&payload, level, VERSION_2, flags)
}

fn validate_level(level: u32) -> Result<()> {
    if level > 9 {
        return Err(GpxmError::InvalidFormat(
            "Compression level must be between 0 and 9.".to_string(),
        ));
    }
    Ok(())
}

fn compress_and_pack(payload: &[u8], level: u32, version: u8, flags: u8) -> Result<Vec<u8>> {
    let original_size = u32::try_from(payload.len()).map_err(|_| {
        GpxmError::InvalidFormat("Input data exceeds maximum supported size.".to_string())
    })?;

    let compressed = compress_to_vec(payload, level as u8);

    let compressed_size = u32::try_from(compressed.len()).map_err(|_| {
        GpxmError::InvalidFormat("Compressed payload exceeds maximum supported size.".to_string())
    })?;

    let header = Header {
        version,
        flags,
        original_size,
        compressed_size,
        checksum: crc32(payload),
    };

    let header_bytes = header.to_binary();
    let mut out = Vec::with_capacity(header_bytes.len() + compressed.len());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&compressed);
    Ok(out)
}