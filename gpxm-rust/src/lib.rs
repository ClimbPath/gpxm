pub mod checksum;
pub mod cleaner;
pub mod decoder;
pub mod delta;
pub mod encoder;
pub mod error;
pub mod exporter;
pub mod header;
pub mod options;
pub mod varint;

pub use decoder::DEFAULT_MAX_OUTPUT_SIZE;
pub use encoder::DEFAULT_LEVEL;
pub use error::{GpxmError, Result};
pub use header::{
    Header, DEFAULT_FLAGS, FLAG_DELTA, FLAG_ELE, FLAG_SENSORS, FLAG_TIME, HEADER_MAGIC,
    HEADER_SIZE, VERSION_1, VERSION_2,
};
pub use options::Options;

pub struct Gpxm {
    max_output_size: u32,
}

impl Default for Gpxm {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_OUTPUT_SIZE)
    }
}

impl Gpxm {
    pub fn new(max_output_size: u32) -> Self {
        Self { max_output_size }
    }

    pub fn encode(&self, gpx_data: &[u8], level: u32, opts: &Options) -> Result<Vec<u8>> {
        encoder::encode(gpx_data, level, opts)
    }

    pub fn encode_v2(&self, gpx_data: &[u8], level: u32, include_sensors: bool) -> Result<Vec<u8>> {
        encoder::encode_v2(gpx_data, level, include_sensors)
    }

    pub fn decode(&self, gpxm_data: &[u8]) -> Result<Vec<u8>> {
        decoder::decode(gpxm_data, self.max_output_size)
    }

    pub fn inspect(&self, gpxm_data: &[u8]) -> Result<Header> {
        decoder::inspect(gpxm_data)
    }

    pub fn verify(&self, gpxm_data: &[u8]) -> Result<Header> {
        let (header, _) = decoder::decode_raw(gpxm_data, self.max_output_size)?;
        Ok(header)
    }

    pub fn upgrade(&self, gpxm_v1_data: &[u8], level: u32, include_sensors: bool) -> Result<Vec<u8>> {
        let (header, payload) = decoder::decode_raw(gpxm_v1_data, self.max_output_size)?;
        if header.version == VERSION_2 {
            return Ok(gpxm_v1_data.to_vec());
        }
        encoder::encode_v2(&payload, level, include_sensors)
    }

    pub fn to_geojson(&self, gpxm_data: &[u8]) -> Result<String> {
        let track = decoder::decode_track_data(gpxm_data, self.max_output_size)?;
        Ok(exporter::to_geojson(&track))
    }

    pub fn to_polyline(&self, gpxm_data: &[u8]) -> Result<String> {
        let track = decoder::decode_track_data(gpxm_data, self.max_output_size)?;
        Ok(exporter::to_polyline(&track))
    }

    pub fn to_csv(&self, gpxm_data: &[u8]) -> Result<String> {
        let track = decoder::decode_track_data(gpxm_data, self.max_output_size)?;
        Ok(exporter::to_csv(&track))
    }
}