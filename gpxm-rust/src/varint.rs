use crate::error::{GpxmError, Result};

pub fn encode_zigzag(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

pub fn decode_zigzag(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

pub fn encode_unsigned(mut value: u64, target: &mut Vec<u8>) {
    while value >= 0x80 {
        target.push(((value & 0x7F) | 0x80) as u8);
        value >>= 7;
    }
    target.push(value as u8);
}

pub fn decode_unsigned(data: &[u8], offset: &mut usize) -> Result<u64> {
    let mut result: u64 = 0;
    let mut shift: u32 = 0;
    loop {
        if *offset >= data.len() {
            return Err(GpxmError::InvalidFormat(
                "unexpected end of varint stream".to_string(),
            ));
        }
        let byte = data[*offset];
        *offset += 1;
        if shift > 56 {
            return Err(GpxmError::InvalidFormat(
                "varint value overflows 64-bit integer".to_string(),
            ));
        }
        result |= ((byte & 0x7F) as u64) << shift;
        if (byte & 0x80) == 0 {
            return Ok(result);
        }
        shift += 7;
    }
}

pub fn encode_signed(value: i64, target: &mut Vec<u8>) {
    encode_unsigned(encode_zigzag(value), target);
}

pub fn decode_signed(data: &[u8], offset: &mut usize) -> Result<i64> {
    Ok(decode_zigzag(decode_unsigned(data, offset)?))
}

pub fn encode_string(value: &str, target: &mut Vec<u8>) {
    let bytes = value.as_bytes();
    encode_unsigned(bytes.len() as u64, target);
    target.extend_from_slice(bytes);
}

pub fn decode_string(data: &[u8], offset: &mut usize) -> Result<String> {
    let len = decode_unsigned(data, offset)? as usize;
    if len > data.len().saturating_sub(*offset) {
        return Err(GpxmError::InvalidFormat(
            "unexpected end of string in delta payload".to_string(),
        ));
    }
    let slice = &data[*offset..*offset + len];
    *offset += len;
    std::str::from_utf8(slice)
        .map(|s| s.to_string())
        .map_err(|_| GpxmError::InvalidFormat("invalid UTF-8 string in delta payload".to_string()))
}