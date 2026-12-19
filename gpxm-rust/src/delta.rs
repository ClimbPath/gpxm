use crate::error::{GpxmError, Result};
use crate::header::{FLAG_DELTA, FLAG_ELE, FLAG_SENSORS, FLAG_TIME};
use crate::options::Options;
use crate::varint::{
    decode_signed, decode_string, decode_unsigned, encode_signed, encode_string, encode_unsigned,
};

pub use crate::xml::{build_gpx_xml, format_iso_utc, parse_gpx, parse_iso8601};

pub fn format_iso8601(timestamp: i64) -> String {
    format_iso_utc(timestamp)
}

const COORD_SCALE: f64 = 10_000_000.0;
const ELE_SCALE: f64 = 100.0;

#[derive(Debug, Clone)]
pub struct TrackPoint {
    pub lat: f64,
    pub lon: f64,
    pub ele: Option<f64>,
    pub time: Option<i64>,
    pub hr: Option<i64>,
    pub cad: Option<i64>,
    pub power: Option<i64>,
    pub atemp: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct Track {
    pub creator: String,
    pub name: String,
    pub track_type: String,
    pub points: Vec<TrackPoint>,
}

pub fn encode_track(track: &Track, include_sensors: bool) -> (Vec<u8>, u8) {
    let mut opts = Options::preserve();
    opts.include_sensors = include_sensors;
    encode_track_with_options(track, &opts)
}

pub fn encode_track_with_options(track: &Track, opts: &Options) -> (Vec<u8>, u8) {
    let points = &track.points;
    let count = points.len();

    let keep_hr = opts.include_sensors && !opts.strip_extensions && !opts.remove_heart_rate;
    let keep_cad = opts.include_sensors && !opts.strip_extensions && !opts.remove_cadence;
    let keep_power = opts.include_sensors && !opts.strip_extensions && !opts.remove_power;
    let keep_atemp = opts.include_sensors && !opts.strip_extensions && !opts.remove_temperature;

    let has_ele = opts.include_ele && points.iter().any(|p| p.ele.is_some());
    let has_time = opts.include_time && points.iter().any(|p| p.time.is_some());
    let has_hr = keep_hr && points.iter().any(|p| p.hr.is_some());
    let has_cad = keep_cad && points.iter().any(|p| p.cad.is_some());
    let has_power = keep_power && points.iter().any(|p| p.power.is_some());
    let has_atemp = keep_atemp && points.iter().any(|p| p.atemp.is_some());
    let has_sensors = has_hr || has_cad || has_power || has_atemp;

    let mut flags = FLAG_DELTA;
    if has_ele {
        flags |= FLAG_ELE;
    }
    if has_time {
        flags |= FLAG_TIME;
    }
    if has_sensors {
        flags |= FLAG_SENSORS;
    }

    let mut buf = Vec::with_capacity(64 + count * 12);
    encode_unsigned(count as u64, &mut buf);
    encode_string(&track.creator, &mut buf);
    encode_string(&track.name, &mut buf);
    encode_string(&track.track_type, &mut buf);

    write_delta_float_col(&mut buf, points, |p| p.lat, COORD_SCALE);
    write_delta_float_col(&mut buf, points, |p| p.lon, COORD_SCALE);

    if has_ele {
        write_optional_float_col(&mut buf, points, |p| p.ele, ELE_SCALE);
    }
    if has_time {
        write_optional_int_col(&mut buf, points, |p| p.time);
    }
    if has_sensors {
        write_optional_int_col(&mut buf, points, |p| if has_hr { p.hr } else { None });
        write_optional_int_col(&mut buf, points, |p| if has_cad { p.cad } else { None });
        write_optional_int_col(&mut buf, points, |p| if has_power { p.power } else { None });
        write_optional_int_col(&mut buf, points, |p| if has_atemp { p.atemp } else { None });
    }

    (buf, flags)
}

pub fn decode_track(payload: &[u8], flags: u8) -> Result<Track> {
    let mut offset = 0usize;
    let count = decode_unsigned(payload, &mut offset)? as usize;
    let creator = decode_string(payload, &mut offset)?;
    let name = decode_string(payload, &mut offset)?;
    let track_type = decode_string(payload, &mut offset)?;

    let lats = read_delta_float_col(payload, &mut offset, count, COORD_SCALE)?;
    let lons = read_delta_float_col(payload, &mut offset, count, COORD_SCALE)?;

    let eles = if flags & FLAG_ELE != 0 {
        read_optional_float_col(payload, &mut offset, count, ELE_SCALE)?
    } else {
        vec![None; count]
    };

    let times = if flags & FLAG_TIME != 0 {
        read_optional_int_col(payload, &mut offset, count)?
    } else {
        vec![None; count]
    };

    let (hrs, cads, powers, atemps) = if flags & FLAG_SENSORS != 0 {
        (
            read_optional_int_col(payload, &mut offset, count)?,
            read_optional_int_col(payload, &mut offset, count)?,
            read_optional_int_col(payload, &mut offset, count)?,
            read_optional_int_col(payload, &mut offset, count)?,
        )
    } else {
        (
            vec![None; count],
            vec![None; count],
            vec![None; count],
            vec![None; count],
        )
    };

    if offset != payload.len() {
        return Err(GpxmError::InvalidFormat(
            "Trailing bytes detected in GPXM v2 payload.".to_string(),
        ));
    }

    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        points.push(TrackPoint {
            lat: lats[i],
            lon: lons[i],
            ele: eles[i],
            time: times[i],
            hr: hrs[i],
            cad: cads[i],
            power: powers[i],
            atemp: atemps[i],
        });
    }

    Ok(Track {
        creator,
        name,
        track_type,
        points,
    })
}

fn write_delta_float_col<F>(buf: &mut Vec<u8>, points: &[TrackPoint], get: F, scale: f64)
where
    F: Fn(&TrackPoint) -> f64,
{
    let mut prev = 0i64;
    for p in points {
        let scaled = (get(p) * scale).round() as i64;
        encode_signed(scaled - prev, buf);
        prev = scaled;
    }
}

fn read_delta_float_col(
    data: &[u8],
    offset: &mut usize,
    count: usize,
    scale: f64,
) -> Result<Vec<f64>> {
    let mut out = Vec::with_capacity(count);
    let mut prev = 0i64;
    for _ in 0..count {
        let val = prev + decode_signed(data, offset)?;
        prev = val;
        out.push(val as f64 / scale);
    }
    Ok(out)
}

fn write_optional_float_col<F>(buf: &mut Vec<u8>, points: &[TrackPoint], get: F, scale: f64)
where
    F: Fn(&TrackPoint) -> Option<f64>,
{
    let bitmap_len = (points.len() + 7) / 8;
    let mut bitmap = vec![0u8; bitmap_len];
    let mut deltas = Vec::new();
    let mut prev = 0i64;

    for (i, p) in points.iter().enumerate() {
        if let Some(v) = get(p) {
            bitmap[i >> 3] |= 1 << (i & 7);
            let scaled = (v * scale).round() as i64;
            encode_signed(scaled - prev, &mut deltas);
            prev = scaled;
        }
    }

    buf.extend_from_slice(&bitmap);
    buf.extend_from_slice(&deltas);
}

fn read_optional_float_col(
    data: &[u8],
    offset: &mut usize,
    count: usize,
    scale: f64,
) -> Result<Vec<Option<f64>>> {
    let bitmap_len = (count + 7) / 8;
    if *offset + bitmap_len > data.len() {
        return Err(GpxmError::InvalidFormat(
            "Unexpected end of payload reading presence bitmap.".to_string(),
        ));
    }
    let bitmap = &data[*offset..*offset + bitmap_len];
    *offset += bitmap_len;

    let mut out = Vec::with_capacity(count);
    let mut prev = 0i64;
    for i in 0..count {
        if (bitmap[i >> 3] & (1 << (i & 7))) == 0 {
            out.push(None);
            continue;
        }
        let val = prev + decode_signed(data, offset)?;
        prev = val;
        out.push(Some(val as f64 / scale));
    }
    Ok(out)
}

fn write_optional_int_col<F>(buf: &mut Vec<u8>, points: &[TrackPoint], get: F)
where
    F: Fn(&TrackPoint) -> Option<i64>,
{
    let bitmap_len = (points.len() + 7) / 8;
    let mut bitmap = vec![0u8; bitmap_len];
    let mut deltas = Vec::new();
    let mut prev = 0i64;

    for (i, p) in points.iter().enumerate() {
        if let Some(v) = get(p) {
            bitmap[i >> 3] |= 1 << (i & 7);
            encode_signed(v - prev, &mut deltas);
            prev = v;
        }
    }

    buf.extend_from_slice(&bitmap);
    buf.extend_from_slice(&deltas);
}

fn read_optional_int_col(
    data: &[u8],
    offset: &mut usize,
    count: usize,
) -> Result<Vec<Option<i64>>> {
    let bitmap_len = (count + 7) / 8;
    if *offset + bitmap_len > data.len() {
        return Err(GpxmError::InvalidFormat(
            "Unexpected end of payload reading presence bitmap.".to_string(),
        ));
    }
    let bitmap = &data[*offset..*offset + bitmap_len];
    *offset += bitmap_len;

    let mut out = Vec::with_capacity(count);
    let mut prev = 0i64;
    for i in 0..count {
        if (bitmap[i >> 3] & (1 << (i & 7))) == 0 {
            out.push(None);
            continue;
        }
        let val = prev + decode_signed(data, offset)?;
        prev = val;
        out.push(Some(val));
    }
    Ok(out)
}