use std::io::Read;

use flate2::read::DeflateDecoder;

use crate::checksum::crc32;
use crate::delta::{build_gpx_xml, decode_track, parse_gpx, Track};
use crate::error::{GpxmError, Result};
use crate::header::{Header, HEADER_SIZE, VERSION_1, VERSION_2};

pub const DEFAULT_MAX_OUTPUT_SIZE: u32 = 67_108_864;

pub fn inspect(gpxm_data: &[u8]) -> Result<Header> {
    Header::from_binary(gpxm_data)
}

pub fn decode_raw(gpxm_data: &[u8], max_output_size: u32) -> Result<(Header, Vec<u8>)> {
    let header = Header::from_binary(gpxm_data)?;
    if header.original_size > max_output_size {
        return Err(GpxmError::InvalidFormat(
            "declared original size exceeds configured maximum output limit".to_string(),
        ));
    }
    let actual_payload = gpxm_data.len() - HEADER_SIZE;
    if actual_payload != header.compressed_size as usize {
        return Err(GpxmError::InvalidFormat(
            "payload length does not match header compressed size".to_string(),
        ));
    }
    let payload = &gpxm_data[HEADER_SIZE..HEADER_SIZE + header.compressed_size as usize];
    let decoder = DeflateDecoder::new(payload);
    let mut decompressed = Vec::with_capacity(header.original_size as usize);
    decoder
        .take(header.original_size as u64 + 1)
        .read_to_end(&mut decompressed)
        .map_err(|_| GpxmError::Compression("failed to inflate GPXM payload".to_string()))?;
    if decompressed.len() != header.original_size as usize {
        return Err(GpxmError::InvalidFormat(
            "decompressed size does not match header original size".to_string(),
        ));
    }
    if crc32(&decompressed) != header.checksum {
        return Err(GpxmError::InvalidFormat(
            "CRC-32 checksum mismatch".to_string(),
        ));
    }
    Ok((header, decompressed))
}

pub fn decode(gpxm_data: &[u8], max_output_size: u32) -> Result<Vec<u8>> {
    let (header, payload) = decode_raw(gpxm_data, max_output_size)?;
    if header.version == VERSION_1 {
        return Ok(payload);
    }
    let track = decode_track(&payload, header.flags)?;
    Ok(build_gpx_xml(&track).into_bytes())
}

pub fn decode_track_data(gpxm_data: &[u8], max_output_size: u32) -> Result<Track> {
    let (header, payload) = decode_raw(gpxm_data, max_output_size)?;
    if header.version == VERSION_2 {
        return decode_track(&payload, header.flags);
    }
    let xml = std::str::from_utf8(&payload)
        .map_err(|_| GpxmError::InvalidFormat("decoded GPX is not valid UTF-8".to_string()))?;
    parse_gpx(xml)
}