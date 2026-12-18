use crate::delta::{format_iso_utc, Track};

pub fn to_geojson(track: &Track) -> String {
    let mut coords = String::new();
    for (i, p) in track.points.iter().enumerate() {
        if i > 0 {
            coords.push(',');
        }
        if let Some(ele) = p.ele {
            coords.push_str(&format!("[{},{},{}]", p.lon, p.lat, ele));
        } else {
            coords.push_str(&format!("[{},{}]", p.lon, p.lat));
        }
    }
    format!(
        "{{\"type\":\"FeatureCollection\",\"features\":[{{\"type\":\"Feature\",\"properties\":{{\"name\":\"{}\",\"type\":\"{}\",\"creator\":\"{}\",\"points\":{}}},\"geometry\":{{\"type\":\"LineString\",\"coordinates\":[{}]}}}}]}}",
        escape_json(&track.name),
        escape_json(&track.track_type),
        escape_json(&track.creator),
        track.points.len(),
        coords
    )
}

pub fn to_polyline(track: &Track) -> String {
    let mut out = String::new();
    let mut prev_lat: i64 = 0;
    let mut prev_lon: i64 = 0;
    for p in &track.points {
        let lat = (p.lat * 100_000.0).round() as i64;
        let lon = (p.lon * 100_000.0).round() as i64;
        encode_polyline_value(lat - prev_lat, &mut out);
        encode_polyline_value(lon - prev_lon, &mut out);
        prev_lat = lat;
        prev_lon = lon;
    }
    out
}

fn encode_polyline_value(value: i64, out: &mut String) {
    let mut v = if value < 0 { !(value << 1) } else { value << 1 };
    while v >= 0x20 {
        out.push(((0x20 | (v & 0x1F)) + 63) as u8 as char);
        v >>= 5;
    }
    out.push((v + 63) as u8 as char);
}

pub fn to_csv(track: &Track) -> String {
    let mut out = String::from("lat,lon,ele,time,hr,cad,power,atemp\n");
    for p in &track.points {
        let ele = p.ele.map(|v| format!("{:.1}", v)).unwrap_or_default();
        let ts = p.time.map(format_iso_utc).unwrap_or_default();
        let hr = p.hr.map(|v| v.to_string()).unwrap_or_default();
        let cad = p.cad.map(|v| v.to_string()).unwrap_or_default();
        let power = p.power.map(|v| v.to_string()).unwrap_or_default();
        let atemp = p.atemp.map(|v| format!("{:.1}", v)).unwrap_or_default();
        out.push_str(&format!(
            "{:.7},{:.7},{},{},{},{},{},{}\n",
            p.lat, p.lon, ele, ts, hr, cad, power, atemp
        ));
    }
    out
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}