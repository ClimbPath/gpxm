use crate::error::{GpxmError, Result};
use crate::header::{FLAG_DELTA, FLAG_ELE, FLAG_SENSORS, FLAG_TIME};
use crate::varint::{
    decode_signed, decode_string, decode_unsigned, encode_signed, encode_string, encode_unsigned,
};

const LAT_LON_SCALE: f64 = 10_000_000.0;
const ELE_SCALE: f64 = 10.0;
const TEMP_SCALE: f64 = 10.0;

#[derive(Debug, Clone, Default)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
    pub ele: Option<f64>,
    pub time: Option<i64>,
    pub hr: Option<i64>,
    pub cad: Option<i64>,
    pub power: Option<i64>,
    pub atemp: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Track {
    pub creator: String,
    pub name: String,
    pub track_type: String,
    pub points: Vec<Point>,
}

pub fn parse_gpx(xml: &str) -> Result<Track> {
    let mut track = Track::default();
    let mut pos = 0;
    let bytes = xml.as_bytes();
    let mut root_seen = false;
    let mut in_trk = false;
    let mut in_ext = false;
    let mut current: Option<Point> = None;
    let mut stack: Vec<String> = Vec::new();
    let mut text = String::new();

    while pos < bytes.len() {
        let Some(rel_lt) = xml[pos..].find('<') else {
            break;
        };
        let lt = pos + rel_lt;
        if lt > pos {
            text.push_str(&xml[pos..lt]);
        }
        if xml[lt..].starts_with("<!--") {
            let end = xml[lt + 4..]
                .find("-->")
                .ok_or_else(|| GpxmError::InvalidFormat("unterminated XML comment".to_string()))?;
            pos = lt + 4 + end + 3;
            continue;
        }
        if xml[lt..].starts_with("<?") {
            let end = xml[lt + 2..]
                .find("?>")
                .ok_or_else(|| GpxmError::InvalidFormat("unterminated PI".to_string()))?;
            pos = lt + 2 + end + 2;
            continue;
        }
        let rel_gt = xml[lt + 1..]
            .find('>')
            .ok_or_else(|| GpxmError::InvalidFormat("unterminated XML tag".to_string()))?;
        let gt = lt + 1 + rel_gt;
        let raw_tag = xml[lt + 1..gt].trim();
        pos = gt + 1;

        if raw_tag.is_empty() || raw_tag.starts_with('!') {
            continue;
        }

        if let Some(closing) = raw_tag.strip_prefix('/') {
            let local = local_name(closing.trim());
            let trimmed = unescape_xml(text.trim());
            text.clear();
            stack.pop();

            if in_trk && current.is_none() && stack.last().map(|s| s.as_str()) == Some("trk") {
                if track.name.is_empty() && local == "name" {
                    track.name = trimmed.clone();
                } else if track.track_type.is_empty() && local == "type" {
                    track.track_type = trimmed.clone();
                }
            }
            if let Some(p) = current.as_mut() {
                if !in_ext {
                    if local == "ele" && !trimmed.is_empty() {
                        p.ele = trimmed.parse::<f64>().ok();
                    } else if local == "time" && !trimmed.is_empty() {
                        p.time = parse_iso_utc(&trimmed);
                    }
                } else {
                    match local {
                        "hr" => p.hr = trimmed.parse::<i64>().ok(),
                        "cad" | "cadence" => p.cad = trimmed.parse::<i64>().ok(),
                        "atemp" | "temp" => p.atemp = trimmed.parse::<f64>().ok(),
                        "PowerInWatts" | "power" => p.power = trimmed.parse::<i64>().ok(),
                        _ => {}
                    }
                }
            }
            if local == "extensions" {
                in_ext = false;
            } else if local == "trkpt" || local == "rtept" {
                if let Some(p) = current.take() {
                    track.points.push(p);
                }
            } else if local == "trk" {
                in_trk = false;
            }
            continue;
        }

        text.clear();
        let self_closing = raw_tag.ends_with('/');
        let content = raw_tag.trim_end_matches('/').trim();
        let (tag_name, attrs) = split_tag_and_attrs(content);
        let local = local_name(tag_name);

        if !root_seen {
            root_seen = true;
            if local != "gpx" {
                return Err(GpxmError::InvalidFormat(
                    "root XML element must be <gpx>".to_string(),
                ));
            }
            if let Some(c) = attrs.iter().find(|(k, _)| *k == "creator") {
                track.creator = unescape_xml(&c.1);
            }
        }

        if local == "trk" {
            in_trk = true;
        } else if local == "trkpt" || local == "rtept" {
            let lat = attrs.iter().find(|(k, _)| *k == "lat").and_then(|(_, v)| v.parse::<f64>().ok());
            let lon = attrs.iter().find(|(k, _)| *k == "lon").and_then(|(_, v)| v.parse::<f64>().ok());
            if let (Some(lat), Some(lon)) = (lat, lon) {
                current = Some(Point {
                    lat,
                    lon,
                    ..Default::default()
                });
            }
        } else if local == "extensions" && current.is_some() {
            in_ext = true;
        }

        if self_closing {
            if local == "trkpt" || local == "rtept" {
                if let Some(p) = current.take() {
                    track.points.push(p);
                }
            }
        } else {
            stack.push(local.to_string());
        }
    }

    if !root_seen {
        return Err(GpxmError::InvalidFormat("failed to parse GPX XML".to_string()));
    }
    Ok(track)
}

pub fn encode_track(track: &Track, include_sensors: bool) -> (Vec<u8>, u8) {
    let has_ele = track.points.iter().any(|p| p.ele.is_some());
    let has_time = track.points.iter().any(|p| p.time.is_some());
    let has_sensors = include_sensors
        && track.points.iter().any(|p| {
            p.hr.is_some() || p.cad.is_some() || p.power.is_some() || p.atemp.is_some()
        });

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

    let mut out = Vec::new();
    encode_string(&track.creator, &mut out);
    encode_string(&track.name, &mut out);
    encode_string(&track.track_type, &mut out);
    encode_unsigned(track.points.len() as u64, &mut out);

    let lats: Vec<i64> = track.points.iter().map(|p| (p.lat * LAT_LON_SCALE).round() as i64).collect();
    let lons: Vec<i64> = track.points.iter().map(|p| (p.lon * LAT_LON_SCALE).round() as i64).collect();
    encode_required_column(&lats, &mut out);
    encode_required_column(&lons, &mut out);

    if has_ele {
        let col: Vec<Option<i64>> = track.points.iter().map(|p| p.ele.map(|v| (v * ELE_SCALE).round() as i64)).collect();
        encode_optional_column(&col, &mut out);
    }
    if has_time {
        let col: Vec<Option<i64>> = track.points.iter().map(|p| p.time).collect();
        encode_optional_column(&col, &mut out);
    }
    if has_sensors {
        let hrs: Vec<Option<i64>> = track.points.iter().map(|p| p.hr).collect();
        let cads: Vec<Option<i64>> = track.points.iter().map(|p| p.cad).collect();
        let powers: Vec<Option<i64>> = track.points.iter().map(|p| p.power).collect();
        let atemps: Vec<Option<i64>> = track.points.iter().map(|p| p.atemp.map(|v| (v * TEMP_SCALE).round() as i64)).collect();
        encode_optional_column(&hrs, &mut out);
        encode_optional_column(&cads, &mut out);
        encode_optional_column(&powers, &mut out);
        encode_optional_column(&atemps, &mut out);
    }

    (out, flags)
}

pub fn decode_track(payload: &[u8], flags: u8) -> Result<Track> {
    if (flags & FLAG_DELTA) == 0 {
        return Err(GpxmError::InvalidFormat(
            "missing delta flag in GPXM 2.0 header".to_string(),
        ));
    }
    let mut offset = 0usize;
    let creator = decode_string(payload, &mut offset)?;
    let name = decode_string(payload, &mut offset)?;
    let track_type = decode_string(payload, &mut offset)?;
    let count = decode_unsigned(payload, &mut offset)? as usize;

    let lats = decode_required_column(payload, &mut offset, count)?;
    let lons = decode_required_column(payload, &mut offset, count)?;

    let has_ele = (flags & FLAG_ELE) != 0;
    let has_time = (flags & FLAG_TIME) != 0;
    let has_sensors = (flags & FLAG_SENSORS) != 0;

    let eles = if has_ele { decode_optional_column(payload, &mut offset, count)? } else { vec![None; count] };
    let times = if has_time { decode_optional_column(payload, &mut offset, count)? } else { vec![None; count] };
    let hrs = if has_sensors { decode_optional_column(payload, &mut offset, count)? } else { vec![None; count] };
    let cads = if has_sensors { decode_optional_column(payload, &mut offset, count)? } else { vec![None; count] };
    let powers = if has_sensors { decode_optional_column(payload, &mut offset, count)? } else { vec![None; count] };
    let atemps = if has_sensors { decode_optional_column(payload, &mut offset, count)? } else { vec![None; count] };

    if offset != payload.len() {
        return Err(GpxmError::InvalidFormat(
            "trailing bytes found in GPXM 2.0 delta payload".to_string(),
        ));
    }

    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        points.push(Point {
            lat: lats[i] as f64 / LAT_LON_SCALE,
            lon: lons[i] as f64 / LAT_LON_SCALE,
            ele: eles[i].map(|v| v as f64 / ELE_SCALE),
            time: times[i],
            hr: hrs[i],
            cad: cads[i],
            power: powers[i],
            atemp: atemps[i].map(|v| v as f64 / TEMP_SCALE),
        });
    }

    Ok(Track {
        creator,
        name,
        track_type,
        points,
    })
}

pub fn build_gpx_xml(track: &Track) -> String {
    let creator = if track.creator.is_empty() { "GPXM 2.0" } else { &track.creator };
    let has_tpx = track.points.iter().any(|p| p.hr.is_some() || p.cad.is_some() || p.atemp.is_some());
    let has_power = track.points.iter().any(|p| p.power.is_some());

    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(&format!(
        "<gpx version=\"1.1\" creator=\"{}\" xmlns=\"http://www.topografix.com/GPX/1/1\"",
        escape_xml(creator)
    ));
    if has_tpx {
        out.push_str(" xmlns:gpxtpx=\"http://www.garmin.com/xmlschemas/TrackPointExtension/v1\"");
    }
    if has_power {
        out.push_str(" xmlns:pwr=\"http://www.garmin.com/xmlschemas/PowerExtension/v1\"");
    }
    out.push_str(">\n  <trk>\n");
    if !track.name.is_empty() {
        out.push_str(&format!("    <name>{}</name>\n", escape_xml(&track.name)));
    }
    if !track.track_type.is_empty() {
        out.push_str(&format!("    <type>{}</type>\n", escape_xml(&track.track_type)));
    }
    out.push_str("    <trkseg>\n");
    for p in &track.points {
        out.push_str(&format!("      <trkpt lat=\"{:.7}\" lon=\"{:.7}\">\n", p.lat, p.lon));
        if let Some(ele) = p.ele {
            out.push_str(&format!("        <ele>{:.1}</ele>\n", ele));
        }
        if let Some(ts) = p.time {
            out.push_str(&format!("        <time>{}</time>\n", format_iso_utc(ts)));
        }
        let p_tpx = p.hr.is_some() || p.cad.is_some() || p.atemp.is_some();
        if p_tpx || p.power.is_some() {
            out.push_str("        <extensions>\n");
            if p_tpx {
                out.push_str("          <gpxtpx:TrackPointExtension>\n");
                if let Some(atemp) = p.atemp {
                    out.push_str(&format!("            <gpxtpx:atemp>{:.1}</gpxtpx:atemp>\n", atemp));
                }
                if let Some(hr) = p.hr {
                    out.push_str(&format!("            <gpxtpx:hr>{}</gpxtpx:hr>\n", hr));
                }
                if let Some(cad) = p.cad {
                    out.push_str(&format!("            <gpxtpx:cad>{}</gpxtpx:cad>\n", cad));
                }
                out.push_str("          </gpxtpx:TrackPointExtension>\n");
            }
            if let Some(power) = p.power {
                out.push_str(&format!("          <pwr:PowerInWatts>{}</pwr:PowerInWatts>\n", power));
            }
            out.push_str("        </extensions>\n");
        }
        out.push_str("      </trkpt>\n");
    }
    out.push_str("    </trkseg>\n  </trk>\n</gpx>\n");
    out
}

fn encode_required_column(values: &[i64], out: &mut Vec<u8>) {
    let mut prev = 0i64;
    for &v in values {
        encode_signed(v - prev, out);
        prev = v;
    }
}

fn decode_required_column(data: &[u8], offset: &mut usize, count: usize) -> Result<Vec<i64>> {
    let mut values = Vec::with_capacity(count);
    let mut prev = 0i64;
    for _ in 0..count {
        let cur = prev + decode_signed(data, offset)?;
        values.push(cur);
        prev = cur;
    }
    Ok(values)
}

fn encode_optional_column(values: &[Option<i64>], out: &mut Vec<u8>) {
    let bitmap_len = (values.len() + 7) / 8;
    let mut bitmap = vec![0u8; bitmap_len];
    for (i, v) in values.iter().enumerate() {
        if v.is_some() {
            bitmap[i >> 3] |= 1 << (i & 7);
        }
    }
    out.extend_from_slice(&bitmap);
    let mut prev = 0i64;
    for v in values.iter().flatten() {
        encode_signed(*v - prev, out);
        prev = *v;
    }
}

fn decode_optional_column(data: &[u8], offset: &mut usize, count: usize) -> Result<Vec<Option<i64>>> {
    let bitmap_len = (count + 7) / 8;
    if bitmap_len > data.len().saturating_sub(*offset) {
        return Err(GpxmError::InvalidFormat(
            "unexpected end of column bitmap".to_string(),
        ));
    }
    let bitmap = &data[*offset..*offset + bitmap_len];
    *offset += bitmap_len;

    let mut values = Vec::with_capacity(count);
    let mut prev = 0i64;
    for i in 0..count {
        if (bitmap[i >> 3] & (1 << (i & 7))) == 0 {
            values.push(None);
            continue;
        }
        let cur = prev + decode_signed(data, offset)?;
        values.push(Some(cur));
        prev = cur;
    }
    Ok(values)
}

fn local_name(tag: &str) -> &str {
    tag.split(':').last().unwrap_or(tag)
}

fn split_tag_and_attrs(content: &str) -> (&str, Vec<(&str, String)>) {
    let mut parts = content.splitn(2, char::is_whitespace);
    let name = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    let mut attrs = Vec::new();
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = &rest[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            break;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            break;
        }
        let quote = bytes[i];
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        let val = rest[val_start..i].to_string();
        if i < bytes.len() {
            i += 1;
        }
        if !key.is_empty() {
            attrs.push((key, val));
        }
    }
    (name, attrs)
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn parse_iso_utc(s: &str) -> Option<i64> {
    if s.len() < 19 {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: i64 = s[5..7].parse().ok()?;
    let d: i64 = s[8..10].parse().ok()?;
    let h: i64 = s[11..13].parse().ok()?;
    let min: i64 = s[14..16].parse().ok()?;
    let sec: i64 = s[17..19].parse().ok()?;
    let days = days_from_civil(y, m, d);
    Some(days * 86_400 + h * 3_600 + min * 60 + sec)
}

pub fn format_iso_utc(ts: i64) -> String {
    let days = ts.div_euclid(86_400);
    let secs = ts.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let h = secs / 3_600;
    let min = (secs % 3_600) / 60;
    let sec = secs % 60;
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, m, d, h, min, sec)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}