use crate::delta::{Track, TrackPoint};
use crate::error::{GpxmError, Result};

const TPX_V1: &str = "http://www.garmin.com/xmlschemas/TrackPointExtension/v1";
const TPX_V2: &str = "http://www.garmin.com/xmlschemas/TrackPointExtension/v2";
const POWER_NS: &str = "http://www.garmin.com/xmlschemas/PowerExtension/v1";
const CLUETRUST_NS: &str = "http://www.cluetrust.com/XML/GPXDATA/1/0";

struct Frame {
    local: String,
    ns_uri: String,
    ns_map: Vec<(String, String)>,
}

pub fn parse_gpx(data: &[u8]) -> Result<Track> {
    let xml = std::str::from_utf8(data).map_err(|_| {
        GpxmError::InvalidFormat("Input GPX data must be valid UTF-8.".to_string())
    })?;
    parse_gpx_str(xml)
}

pub fn parse_gpx_str(xml: &str) -> Result<Track> {
    let mut track = Track::default();
    let mut root_seen = false;
    let mut pos = 0usize;
    let len = xml.len();

    let mut stack: Vec<Frame> = Vec::new();
    let mut trk_depth = 0usize;
    let mut ext_depth = 0usize;
    let mut current_pt: Option<TrackPoint> = None;
    let mut text_buf = String::new();

    while pos < len {
        let Some(rel_lt) = xml[pos..].find('<') else {
            break;
        };
        let lt = pos + rel_lt;
        if lt > pos {
            text_buf.push_str(&xml[pos..lt]);
        }

        if xml[lt..].starts_with("<!--") {
            let Some(rel_end) = xml[lt + 4..].find("-->") else {
                return Err(GpxmError::InvalidFormat("Unterminated XML comment.".to_string()));
            };
            pos = lt + 4 + rel_end + 3;
            continue;
        }
        if xml[lt..].starts_with("<?") {
            let Some(rel_end) = xml[lt + 2..].find("?>") else {
                return Err(GpxmError::InvalidFormat(
                    "Unterminated XML processing instruction.".to_string(),
                ));
            };
            pos = lt + 2 + rel_end + 2;
            continue;
        }
        if xml[lt..].starts_with("<![CDATA[") {
            let Some(rel_end) = xml[lt + 9..].find("]]>") else {
                return Err(GpxmError::InvalidFormat("Unterminated CDATA section.".to_string()));
            };
            text_buf.push_str(&xml[lt + 9..lt + 9 + rel_end]);
            pos = lt + 9 + rel_end + 3;
            continue;
        }
        if xml[lt..].starts_with("<!") {
            let Some(gt) = find_tag_end(xml, lt + 2) else {
                return Err(GpxmError::InvalidFormat("Unterminated XML declaration.".to_string()));
            };
            pos = gt + 1;
            continue;
        }

        let Some(gt) = find_tag_end(xml, lt + 1) else {
            return Err(GpxmError::InvalidFormat("Unterminated XML tag.".to_string()));
        };
        let raw_tag = xml[lt + 1..gt].trim();
        pos = gt + 1;

        if raw_tag.is_empty() {
            return Err(GpxmError::InvalidFormat("Empty XML tag.".to_string()));
        }

        if let Some(closing) = raw_tag.strip_prefix('/') {
            let text = unescape_xml(text_buf.trim());
            text_buf.clear();

            if let Some(frame) = stack.pop() {
                let parent_local = stack.last().map(|f| f.local.as_str()).unwrap_or("");
                let closing_local = local_name(closing.trim());

                if trk_depth > 0 && current_pt.is_none() && parent_local == "trk" {
                    if closing_local.eq_ignore_ascii_case("name")
                        && track.name.is_empty()
                        && !text.is_empty()
                    {
                        track.name = text;
                    } else if closing_local.eq_ignore_ascii_case("type")
                        && track.track_type.is_empty()
                        && !text.is_empty()
                    {
                        track.track_type = text;
                    }
                } else if let Some(ref mut pt) = current_pt {
                    if ext_depth == 0 {
                        if frame.local == "ele" && !text.is_empty() {
                            if let Ok(v) = text.parse::<f64>() {
                                pt.ele = Some(v);
                            }
                        } else if frame.local == "time" && !text.is_empty() {
                            pt.time = parse_iso8601(&text);
                        }
                    } else {
                        apply_sensor(&frame.ns_uri, &frame.local, &text, pt);
                    }
                }

                if frame.local == "extensions" && ext_depth > 0 {
                    ext_depth -= 1;
                } else if frame.local == "trkpt" || frame.local == "rtept" {
                    if let Some(pt) = current_pt.take() {
                        track.points.push(pt);
                    }
                    ext_depth = 0;
                } else if frame.local == "trk" && trk_depth > 0 {
                    trk_depth -= 1;
                }
            }
            continue;
        }

        text_buf.clear();
        let (content, self_closing) = match raw_tag.strip_suffix('/') {
            Some(c) => (c.trim_end(), true),
            None => (raw_tag, false),
        };
        let (tag_name, attrs_str) = match content.find(|c: char| c.is_whitespace()) {
            Some(idx) => (&content[..idx], &content[idx..]),
            None => (content, ""),
        };

        let attrs = parse_attrs(attrs_str);
        let parent_ns = stack.last().map(|f| f.ns_map.as_slice()).unwrap_or(&[]);
        let mut ns_map = parent_ns.to_vec();
        for (k, v) in &attrs {
            if k == "xmlns" {
                set_ns(&mut ns_map, "", v);
            } else if let Some(prefix) = k.strip_prefix("xmlns:") {
                set_ns(&mut ns_map, prefix, v);
            }
        }

        let (prefix, local_raw) = split_qname(tag_name);
        let local = local_raw.to_ascii_lowercase();
        let ns_uri = lookup_ns(&ns_map, prefix).to_string();

        if !root_seen {
            root_seen = true;
            if local != "gpx" {
                return Err(GpxmError::InvalidFormat(
                    "Root XML element must be <gpx>.".to_string(),
                ));
            }
            if let Some(c) = find_attr(&attrs, "creator") {
                track.creator = unescape_xml(c);
            }
        }

        if local == "trk" {
            if !self_closing {
                trk_depth += 1;
            }
        } else if local == "trkpt" || local == "rtept" {
            if let (Some(lat_s), Some(lon_s)) = (find_attr(&attrs, "lat"), find_attr(&attrs, "lon")) {
                let lat = lat_s.trim().parse::<f64>().map_err(|_| {
                    GpxmError::InvalidFormat("Invalid lat attribute.".to_string())
                })?;
                let lon = lon_s.trim().parse::<f64>().map_err(|_| {
                    GpxmError::InvalidFormat("Invalid lon attribute.".to_string())
                })?;
                let pt = TrackPoint {
                    lat,
                    lon,
                    ele: None,
                    time: None,
                    hr: None,
                    cad: None,
                    power: None,
                    atemp: None,
                };
                if self_closing {
                    track.points.push(pt);
                } else {
                    current_pt = Some(pt);
                    ext_depth = 0;
                }
            }
        } else if local == "extensions" && current_pt.is_some() && !self_closing {
            ext_depth += 1;
        }

        if !self_closing {
            stack.push(Frame {
                local,
                ns_uri,
                ns_map,
            });
        }
    }

    if !root_seen {
        return Err(GpxmError::InvalidFormat(
            "Empty or invalid GPX XML document.".to_string(),
        ));
    }

    Ok(track)
}

pub fn build_gpx_xml(track: &Track) -> Vec<u8> {
    let mut out = String::with_capacity(256 + track.points.len() * 128);
    let creator = if track.creator.is_empty() {
        "GPXM"
    } else {
        track.creator.as_str()
    };

    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<gpx version=\"1.1\" creator=\"");
    out.push_str(&escape_xml(creator));
    out.push_str("\" xmlns=\"http://www.topografix.com/GPX/1/1\" xmlns:gpxtpx=\"http://www.garmin.com/xmlschemas/TrackPointExtension/v1\">\n");
    out.push_str("  <trk>\n");
    if !track.name.is_empty() {
        out.push_str("    <name>");
        out.push_str(&escape_xml(&track.name));
        out.push_str("</name>\n");
    }
    if !track.track_type.is_empty() {
        out.push_str("    <type>");
        out.push_str(&escape_xml(&track.track_type));
        out.push_str("</type>\n");
    }
    out.push_str("    <trkseg>\n");

    for pt in &track.points {
        let has_sensors =
            pt.hr.is_some() || pt.cad.is_some() || pt.power.is_some() || pt.atemp.is_some();
        if pt.ele.is_none() && pt.time.is_none() && !has_sensors {
            out.push_str(&format!(
                "      <trkpt lat=\"{:.7}\" lon=\"{:.7}\"/>\n",
                pt.lat, pt.lon
            ));
            continue;
        }
        out.push_str(&format!(
            "      <trkpt lat=\"{:.7}\" lon=\"{:.7}\">\n",
            pt.lat, pt.lon
        ));
        if let Some(ele) = pt.ele {
            let formatted = format!("{ele:.2}");
            let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
            out.push_str(&format!("        <ele>{trimmed}</ele>\n"));
        }
        if let Some(ts) = pt.time {
            out.push_str(&format!("        <time>{}</time>\n", format_iso_utc(ts)));
        }
        if has_sensors {
            out.push_str("        <extensions>\n");
            if let Some(p) = pt.power {
                out.push_str(&format!("          <power>{p}</power>\n"));
            }
            if pt.hr.is_some() || pt.cad.is_some() || pt.atemp.is_some() {
                out.push_str("          <gpxtpx:TrackPointExtension>\n");
                if let Some(hr) = pt.hr {
                    out.push_str(&format!("            <gpxtpx:hr>{hr}</gpxtpx:hr>\n"));
                }
                if let Some(cad) = pt.cad {
                    out.push_str(&format!("            <gpxtpx:cad>{cad}</gpxtpx:cad>\n"));
                }
                if let Some(atemp) = pt.atemp {
                    out.push_str(&format!(
                        "            <gpxtpx:atemp>{atemp}</gpxtpx:atemp>\n"
                    ));
                }
                out.push_str("          </gpxtpx:TrackPointExtension>\n");
            }
            out.push_str("        </extensions>\n");
        }
        out.push_str("      </trkpt>\n");
    }

    out.push_str("    </trkseg>\n  </trk>\n</gpx>\n");
    out.into_bytes()
}

fn apply_sensor(ns: &str, local: &str, text: &str, pt: &mut TrackPoint) {
    if text.is_empty() {
        return;
    }
    if ns == TPX_V1 || ns == TPX_V2 {
        match local {
            "hr" => pt.hr = text.parse::<f64>().ok().map(|v| v.round() as i64),
            "cad" => pt.cad = text.parse::<f64>().ok().map(|v| v.round() as i64),
            "atemp" => pt.atemp = text.parse::<f64>().ok().map(|v| v.round() as i64),
            _ => {}
        }
    } else if ns == POWER_NS && local == "powerinwatts" {
        pt.power = text.parse::<f64>().ok().map(|v| v.round() as i64);
    } else if ns == CLUETRUST_NS {
        match local {
            "hr" => pt.hr = text.parse::<f64>().ok().map(|v| v.round() as i64),
            "cadence" => pt.cad = text.parse::<f64>().ok().map(|v| v.round() as i64),
            "temp" => pt.atemp = text.parse::<f64>().ok().map(|v| v.round() as i64),
            _ => {}
        }
    } else {
        match local {
            "hr" => pt.hr = text.parse::<f64>().ok().map(|v| v.round() as i64),
            "cad" | "cadence" => pt.cad = text.parse::<f64>().ok().map(|v| v.round() as i64),
            "power" | "powerinwatts" => {
                pt.power = text.parse::<f64>().ok().map(|v| v.round() as i64)
            }
            "atemp" | "temp" => pt.atemp = text.parse::<f64>().ok().map(|v| v.round() as i64),
            _ => {}
        }
    }
}

fn split_qname(qname: &str) -> (&str, &str) {
    match qname.find(':') {
        Some(idx) => (&qname[..idx], &qname[idx + 1..]),
        None => ("", qname),
    }
}

fn local_name(name: &str) -> &str {
    match name.rfind(':') {
        Some(idx) => &name[idx + 1..],
        None => name,
    }
}

fn set_ns(map: &mut Vec<(String, String)>, prefix: &str, uri: &str) {
    if let Some(entry) = map.iter_mut().find(|(p, _)| p == prefix) {
        entry.1 = uri.to_string();
    } else {
        map.push((prefix.to_string(), uri.to_string()));
    }
}

fn lookup_ns<'a>(map: &'a [(String, String)], prefix: &str) -> &'a str {
    map.iter()
        .find(|(p, _)| p == prefix)
        .map(|(_, u)| u.as_str())
        .unwrap_or("")
}

fn find_tag_end(xml: &str, start: usize) -> Option<usize> {
    let bytes = xml.as_bytes();
    let mut quote = 0u8;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if quote != 0 {
            if b == quote {
                quote = 0;
            }
        } else if b == b'"' || b == b'\'' {
            quote = b;
        } else if b == b'>' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn parse_attrs(attrs: &str) -> Vec<(String, String)> {
    let bytes = attrs.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if name_start == i {
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }
        let name = &attrs[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let q = bytes[i];
        if q != b'"' && q != b'\'' {
            continue;
        }
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != q {
            i += 1;
        }
        let val = &attrs[val_start..i];
        if i < bytes.len() {
            i += 1;
        }
        out.push((name.to_string(), val.to_string()));
    }
    out
}

fn find_attr<'a>(attrs: &'a [(String, String)], target: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(target))
        .map(|(_, v)| v.as_str())
}

pub fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn unescape_xml(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let entity = &after[..semi];
            let decoded = match entity {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "amp" => Some('&'),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

pub fn parse_iso8601(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b' ') {
        return None;
    }
    let year: i64 = s[0..4].parse().ok()?;
    let month: u32 = s[5..7].parse().ok()?;
    let day: u32 = s[8..10].parse().ok()?;
    let hour: i64 = s[11..13].parse().ok()?;
    let min: i64 = s[14..16].parse().ok()?;
    let sec: i64 = s[17..19].parse().ok()?;
    let days = days_from_civil(year, month, day);
    let mut total = days * 86_400 + hour * 3_600 + min * 60 + sec;

    let mut rest = &s[19..];
    if rest.starts_with('.') {
        let end = rest[1..]
            .find(|c: char| !c.is_ascii_digit())
            .map(|idx| idx + 1)
            .unwrap_or(rest.len());
        rest = &rest[end..];
    }
    if rest.len() >= 6 && (rest.starts_with('+') || rest.starts_with('-')) {
        let sign = if rest.starts_with('+') { 1i64 } else { -1i64 };
        if let (Ok(oh), Ok(om)) = (rest[1..3].parse::<i64>(), rest[4..6].parse::<i64>()) {
            total -= sign * (oh * 3_600 + om * 60);
        }
    }
    Some(total)
}

pub fn format_iso_utc(timestamp: i64) -> String {
    let days = timestamp.div_euclid(86_400);
    let secs = timestamp.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = secs / 3_600;
    let min = (secs % 3_600) / 60;
    let sec = secs % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}