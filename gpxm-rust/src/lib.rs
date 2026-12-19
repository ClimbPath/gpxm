pub mod checksum;
pub mod decoder;
pub mod delta;
pub mod encoder;
pub mod error;
pub mod exporter;
pub mod header;
pub mod options;
pub mod varint;
pub mod xml;

use std::collections::BTreeMap;

pub use encoder::DEFAULT_LEVEL;
pub use error::{GpxmError, Result};
pub use header::{
    Header, DEFAULT_FLAGS, FLAG_DELTA, FLAG_ELE, FLAG_SENSORS, FLAG_TIME, HEADER_SIZE, VERSION_1,
    VERSION_2,
};
pub use options::Options;

pub const VERSION: &str = "2.0.0";
pub const DEFAULT_MAX_OUTPUT_SIZE: usize = 67_108_864;

#[derive(Debug, Clone)]
pub struct Bounds {
    pub min_lat: f64,
    pub max_lat: f64,
    pub min_lon: f64,
    pub max_lon: f64,
}

#[derive(Debug, Clone)]
pub struct ElevationStats {
    pub min: f64,
    pub max: f64,
    pub gain: f64,
    pub loss: f64,
}

#[derive(Debug, Clone)]
pub struct TimeStats {
    pub start: String,
    pub end: String,
    pub duration_seconds: i64,
}

#[derive(Debug, Clone)]
pub struct SensorStats {
    pub min: i64,
    pub max: i64,
    pub avg: f64,
}

#[derive(Debug, Clone)]
pub struct TrackStats {
    pub version: u8,
    pub flags: String,
    pub original_size: u32,
    pub compressed_size: u32,
    pub total_size: u32,
    pub crc32: String,
    pub creator: String,
    pub name: String,
    pub track_type: String,
    pub points: usize,
    pub distance_km: f64,
    pub bounds: Option<Bounds>,
    pub elevation: Option<ElevationStats>,
    pub time: Option<TimeStats>,
    pub sensors: BTreeMap<String, SensorStats>,
}

#[derive(Debug, Clone)]
pub struct VersionInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub implementation: &'static str,
    pub runtime: String,
    pub formats: Vec<&'static str>,
}

#[derive(Debug, Clone)]
pub struct Gpxm {
    max_output_size: usize,
}

impl Default for Gpxm {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_OUTPUT_SIZE)
    }
}

impl Gpxm {
    pub fn new(max_output_size: usize) -> Self {
        let limit = if max_output_size == 0 {
            DEFAULT_MAX_OUTPUT_SIZE
        } else {
            max_output_size
        };
        Self {
            max_output_size: limit,
        }
    }

    pub fn version_info() -> VersionInfo {
        VersionInfo {
            name: "gpxm",
            version: VERSION,
            implementation: "gpxm-rust",
            runtime: format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH),
            formats: vec!["1.0", "2.0"],
        }
    }

    pub fn encode(&self, gpx_data: &[u8], level: u32) -> Result<Vec<u8>> {
        encoder::encode(gpx_data, level)
    }

    pub fn encode_v2(&self, gpx_data: &[u8], level: u32, include_sensors: bool) -> Result<Vec<u8>> {
        encoder::encode_v2(gpx_data, level, include_sensors)
    }

    pub fn encode_v2_with_options(
        &self,
        gpx_data: &[u8],
        level: u32,
        options: &Options,
    ) -> Result<Vec<u8>> {
        encoder::encode_v2_with_options(gpx_data, level, options)
    }

    pub fn decode(&self, gpxm_data: &[u8]) -> Result<Vec<u8>> {
        decoder::decode(gpxm_data, self.max_output_size)
    }

    pub fn inspect(&self, gpxm_data: &[u8]) -> Result<Header> {
        Header::from_binary(gpxm_data)
    }

    pub fn verify(&self, gpxm_data: &[u8]) -> Result<Header> {
        let (header, _) = decoder::decode_raw(gpxm_data, self.max_output_size)?;
        Ok(header)
    }

    pub fn upgrade(&self, gpxm_data: &[u8], level: u32, include_sensors: bool) -> Result<Vec<u8>> {
        let mut opts = Options::preserve();
        opts.include_sensors = include_sensors;
        self.upgrade_with_options(gpxm_data, level, &opts)
    }

    pub fn upgrade_with_options(
        &self,
        gpxm_data: &[u8],
        level: u32,
        options: &Options,
    ) -> Result<Vec<u8>> {
        let (header, payload) = decoder::decode_raw(gpxm_data, self.max_output_size)?;
        if header.version == VERSION_2 {
            return Ok(gpxm_data.to_vec());
        }
        encoder::encode_v2_with_options(&payload, level, options)
    }

    pub fn stats(&self, gpxm_data: &[u8]) -> Result<TrackStats> {
        let (header, payload) = decoder::decode_raw(gpxm_data, self.max_output_size)?;
        let track = if header.version == VERSION_2 {
            delta::decode_track(&payload, header.flags)?
        } else {
            delta::parse_gpx(&payload)?
        };

        let count = track.points.len();
        let mut distance_meters = 0.0f64;
        let mut bounds: Option<Bounds> = None;
        let mut min_ele: Option<f64> = None;
        let mut max_ele: Option<f64> = None;
        let mut ele_gain = 0.0f64;
        let mut ele_loss = 0.0f64;
        let mut prev_ele: Option<f64> = None;
        let mut start_time: Option<i64> = None;
        let mut end_time: Option<i64> = None;

        let mut hr_vals = Vec::new();
        let mut cad_vals = Vec::new();
        let mut power_vals = Vec::new();
        let mut atemp_vals = Vec::new();

        for (i, pt) in track.points.iter().enumerate() {
            match bounds {
                None => {
                    bounds = Some(Bounds {
                        min_lat: pt.lat,
                        max_lat: pt.lat,
                        min_lon: pt.lon,
                        max_lon: pt.lon,
                    });
                }
                Some(ref mut b) => {
                    b.min_lat = b.min_lat.min(pt.lat);
                    b.max_lat = b.max_lat.max(pt.lat);
                    b.min_lon = b.min_lon.min(pt.lon);
                    b.max_lon = b.max_lon.max(pt.lon);
                }
            }

            if i > 0 {
                let prev = &track.points[i - 1];
                distance_meters += haversine(prev.lat, prev.lon, pt.lat, pt.lon);
            }

            if let Some(ele) = pt.ele {
                min_ele = Some(min_ele.map_or(ele, |m| m.min(ele)));
                max_ele = Some(max_ele.map_or(ele, |m| m.max(ele)));
                if let Some(p) = prev_ele {
                    let diff = ele - p;
                    if diff > 0.0 {
                        ele_gain += diff;
                    } else if diff < 0.0 {
                        ele_loss += diff.abs();
                    }
                }
                prev_ele = Some(ele);
            }

            if let Some(ts) = pt.time {
                start_time = Some(start_time.map_or(ts, |m| m.min(ts)));
                end_time = Some(end_time.map_or(ts, |m| m.max(ts)));
            }

            if let Some(v) = pt.hr {
                hr_vals.push(v);
            }
            if let Some(v) = pt.cad {
                cad_vals.push(v);
            }
            if let Some(v) = pt.power {
                power_vals.push(v);
            }
            if let Some(v) = pt.atemp {
                atemp_vals.push(v);
            }
        }

        let elevation = match (min_ele, max_ele) {
            (Some(min_v), Some(max_v)) => Some(ElevationStats {
                min: (min_v * 100.0).round() / 100.0,
                max: (max_v * 100.0).round() / 100.0,
                gain: (ele_gain * 100.0).round() / 100.0,
                loss: (ele_loss * 100.0).round() / 100.0,
            }),
            _ => None,
        };

        let time = match (start_time, end_time) {
            (Some(s), Some(e)) => Some(TimeStats {
                start: delta::format_iso_utc(s),
                end: delta::format_iso_utc(e),
                duration_seconds: (e - s).max(0),
            }),
            _ => None,
        };

        let mut sensors = BTreeMap::new();
        insert_sensor_stats(&mut sensors, "hr", &hr_vals);
        insert_sensor_stats(&mut sensors, "cad", &cad_vals);
        insert_sensor_stats(&mut sensors, "power", &power_vals);
        insert_sensor_stats(&mut sensors, "atemp", &atemp_vals);

        Ok(TrackStats {
            version: header.version,
            flags: format!("0x{:02X}", header.flags),
            original_size: header.original_size,
            compressed_size: header.compressed_size,
            total_size: header.compressed_size + HEADER_SIZE as u32,
            crc32: format!("{:08X}", header.checksum),
            creator: track.creator,
            name: track.name,
            track_type: track.track_type,
            points: count,
            distance_km: ((distance_meters / 1000.0) * 1000.0).round() / 1000.0,
            bounds,
            elevation,
            time,
            sensors,
        })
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

fn insert_sensor_stats(map: &mut BTreeMap<String, SensorStats>, key: &str, vals: &[i64]) {
    if vals.is_empty() {
        return;
    }
    let mut min_v = vals[0];
    let mut max_v = vals[0];
    let mut sum = 0i128;
    for &v in vals {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
        sum += v as i128;
    }
    let avg = ((sum as f64 / vals.len() as f64) * 10.0).round() / 10.0;
    map.insert(
        key.to_string(),
        SensorStats {
            min: min_v,
            max: max_v,
            avg,
        },
    );
}

fn haversine(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0f64;
    let p1 = lat1.to_radians();
    let p2 = lat2.to_radians();
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().min(1.0).asin()
}