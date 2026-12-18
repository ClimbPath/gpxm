use crate::error::{GpxmError, Result};

pub const HEADER_MAGIC: &[u8; 4] = b"GPXM";
pub const VERSION_1: u8 = 0x01;
pub const VERSION_2: u8 = 0x02;
pub const DEFAULT_FLAGS: u8 = 0x00;
pub const FLAG_DELTA: u8 = 0x01;
pub const FLAG_ELE: u8 = 0x02;
pub const FLAG_TIME: u8 = 0x04;
pub const FLAG_SENSORS: u8 = 0x08;
pub const HEADER_SIZE: usize = 18;
pub const MAX_UINT32: usize = u32::MAX as usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub original_size: u32,
    pub compressed_size: u32,
    pub checksum: u32,
    pub version: u8,
    pub flags: u8,
}

impl Header {
    pub fn new(
        original_size: u32,
        compressed_size: u32,
        checksum: u32,
        version: u8,
        flags: u8,
    ) -> Result<Self> {
        if version != VERSION_1 && version != VERSION_2 {
            return Err(GpxmError::InvalidFormat(format!(
                "unsupported GPXM version: {}",
                version
            )));
        }
        if version == VERSION_1 && flags != 0 {
            return Err(GpxmError::InvalidFormat(format!(
                "unsupported GPXM flags for version 1: 0x{:02X}",
                flags
            )));
        }
        if version == VERSION_2 && (flags & !0x0F) != 0 {
            return Err(GpxmError::InvalidFormat(format!(
                "unsupported GPXM flags for version 2: 0x{:02X}",
                flags
            )));
        }
        Ok(Self {
            original_size,
            compressed_size,
            checksum,
            version,
            flags,
        })
    }

    pub fn to_binary(&self) -> [u8; HEADER_SIZE] {
        let mut buf = [0u8; HEADER_SIZE];
        buf[0..4].copy_from_slice(HEADER_MAGIC);
        buf[4] = self.version;
        buf[5] = self.flags;
        buf[6..10].copy_from_slice(&self.original_size.to_be_bytes());
        buf[10..14].copy_from_slice(&self.compressed_size.to_be_bytes());
        buf[14..18].copy_from_slice(&self.checksum.to_be_bytes());
        buf
    }

    pub fn from_binary(data: &[u8]) -> Result<Self> {
        if data.len() < HEADER_SIZE {
            return Err(GpxmError::InvalidFormat(
                "input is shorter than the 18-byte GPXM header".to_string(),
            ));
        }
        if &data[0..4] != HEADER_MAGIC {
            return Err(GpxmError::InvalidFormat(
                "invalid GPXM magic bytes".to_string(),
            ));
        }
        let version = data[4];
        let flags = data[5];
        let original_size = u32::from_be_bytes([data[6], data[7], data[8], data[9]]);
        let compressed_size = u32::from_be_bytes([data[10], data[11], data[12], data[13]]);
        let checksum = u32::from_be_bytes([data[14], data[15], data[16], data[17]]);
        Self::new(original_size, compressed_size, checksum, version, flags)
    }
}