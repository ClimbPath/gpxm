use std::collections::HashMap;

use crate::error::{GpxmError, Result};
use crate::options::Options;

const GARMIN_TPX1: &str = "http://www.garmin.com/xmlschemas/TrackPointExtension/v1";
const GARMIN_TPX2: &str = "http://www.garmin.com/xmlschemas/TrackPointExtension/v2";
const GARMIN_POWER_NS: &str = "http://www.garmin.com/xmlschemas/PowerExtension/v1";
const GARMIN_GPX_EXT_NS: &str = "http://www.garmin.com/xmlschemas/GpxExtensions/v3";
const CLUETRUST_NS: &str = "http://www.cluetrust.com/XML/GPXDATA/1/0";

const EXTRA_SENSORS: &[&str] = &[
    "depth",
    "speed",
    "course",
    "bearing",
    "distance",
    "seaLevelPressure",
];

struct OpenWrapper {
    tag_text: String,
    local: String,
    has_meaningful_content: bool,
    children_buf: String,
}

pub fn clean_gpx(gpx_data: &[u8], opts: &Options) -> Result<Vec<u8>> {
    if !opts.should_clean() {
        return Ok(gpx_data.to_vec());
    }
    let xml = std::str::from_utf8(gpx_data)
        .map_err(|_| GpxmError::InvalidFormat("input GPX is not valid UTF-8".to_string()))?;

    let mut out = String::with_capacity(xml.len());
    let mut ns_stack: Vec<HashMap<String, String>> = vec![HashMap::new()];
    let mut wrapper_stack: Vec<OpenWrapper> = Vec::new();
    let mut in_extensions: usize = 0;
    let mut skip_depth: usize = 0;
    let mut pos: usize = 0;

    while pos < xml.len() {
        let Some(rel_lt) = xml[pos..].find('<') else {
            emit_text(&xml[pos..], skip_depth, &mut wrapper_stack, &mut out);
            break;
        };
        let lt = pos + rel_lt;
        if lt > pos {
            emit_text(&xml[pos..lt], skip_depth, &mut wrapper_stack, &mut out);
        }

        if xml[lt..].starts_with("<!--") {
            let end = xml[lt + 4..]
                .find("-->")
                .ok_or_else(|| GpxmError::InvalidFormat("unterminated XML comment".to_string()))?;
            let token = &xml[lt..lt + 4 + end + 3];
            emit_raw(token, skip_depth, &mut wrapper_stack, &mut out);
            pos = lt + 4 + end + 3;
            continue;
        }
        if xml[lt..].starts_with("<?") {
            let end = xml[lt + 2..]
                .find("?>")
                .ok_or_else(|| GpxmError::InvalidFormat("unterminated processing instruction".to_string()))?;
            let token = &xml[lt..lt + 2 + end + 2];
            emit_raw(token, skip_depth, &mut wrapper_stack, &mut out);
            pos = lt + 2 + end + 2;
            continue;
        }
        if xml[lt..].starts_with("<![CDATA[") {
            let end = xml[lt + 9..]
                .find("]]>")
                .ok_or_else(|| GpxmError::InvalidFormat("unterminated CDATA section".to_string()))?;
            let token = &xml[lt..lt + 9 + end + 3];
            emit_text(token, skip_depth, &mut wrapper_stack, &mut out);
            pos = lt + 9 + end + 3;
            continue;
        }

        let rel_gt = xml[lt + 1..]
            .find('>')
            .ok_or_else(|| GpxmError::InvalidFormat("unterminated XML tag".to_string()))?;
        let gt = lt + 1 + rel_gt;
        let full_tag = &xml[lt..=gt];
        let inner = xml[lt + 1..gt].trim();
        pos = gt + 1;

        if inner.is_empty() || inner.starts_with('!') {
            emit_raw(full_tag, skip_depth, &mut wrapper_stack, &mut out);
            continue;
        }

        if let Some(closing) = inner.strip_prefix('/') {
            if skip_depth > 0 {
                skip_depth -= 1;
                if ns_stack.len() > 1 {
                    ns_stack.pop();
                }
                continue;
            }
            let local = split_qname(closing.trim()).1;
            if let Some(w) = wrapper_stack.last() {
                if w.local == local {
                    let closed = wrapper_stack.pop().unwrap();
                    if closed.local == "extensions" && in_extensions > 0 {
                        in_extensions -= 1;
                    }
                    if ns_stack.len() > 1 {
                        ns_stack.pop();
                    }
                    if closed.has_meaningful_content {
                        let mut block = closed.tag_text;
                        block.push_str(&closed.children_buf);
                        block.push_str(full_tag);
                        emit_meaningful(&block, &mut wrapper_stack, &mut out);
                    }
                    continue;
                }
            }
            if local == "extensions" && in_extensions > 0 {
                in_extensions -= 1;
            }
            if ns_stack.len() > 1 {
                ns_stack.pop();
            }
            emit_meaningful(full_tag, &mut wrapper_stack, &mut out);
            continue;
        }

        let self_closing = inner.ends_with('/');
        let content = inner.trim_end_matches('/').trim();
        let (qname, attrs) = split_tag_and_attrs(content);
        let (prefix, local) = split_qname(qname);

        let mut scope = ns_stack.last().cloned().unwrap_or_default();
        for (k, v) in &attrs {
            if *k == "xmlns" {
                scope.insert(String::new(), v.clone());
            } else if let Some(p) = k.strip_prefix("xmlns:") {
                scope.insert(p.to_string(), v.clone());
            }
        }
        let ns_uri = scope.get(prefix).map(|s| s.as_str()).unwrap_or("");

        if skip_depth > 0 {
            if !self_closing {
                skip_depth += 1;
                ns_stack.push(scope);
            }
            continue;
        }

        if local == "extensions" && opts.strip_extensions {
            if !self_closing {
                skip_depth = 1;
                ns_stack.push(scope);
            }
            continue;
        }

        if in_extensions > 0 && should_drop_element(ns_uri, local, opts) {
            if !self_closing {
                skip_depth = 1;
                ns_stack.push(scope);
            }
            continue;
        }

        if self_closing {
            if local != "extensions" && !is_tpx_wrapper(ns_uri, local) {
                emit_meaningful(full_tag, &mut wrapper_stack, &mut out);
            }
            continue;
        }

        if local == "extensions" {
            in_extensions += 1;
            ns_stack.push(scope);
            wrapper_stack.push(OpenWrapper {
                tag_text: full_tag.to_string(),
                local: local.to_string(),
                has_meaningful_content: false,
                children_buf: String::new(),
            });
            continue;
        }

        if in_extensions > 0 && is_tpx_wrapper(ns_uri, local) {
            ns_stack.push(scope);
            wrapper_stack.push(OpenWrapper {
                tag_text: full_tag.to_string(),
                local: local.to_string(),
                has_meaningful_content: false,
                children_buf: String::new(),
            });
            continue;
        }

        ns_stack.push(scope);
        emit_meaningful(full_tag, &mut wrapper_stack, &mut out);
    }

    Ok(out.into_bytes())
}

fn is_tpx_wrapper(ns: &str, local: &str) -> bool {
    (ns == GARMIN_TPX1 || ns == GARMIN_TPX2) && local == "TrackPointExtension"
}

fn should_drop_element(ns: &str, local: &str, opts: &Options) -> bool {
    if opts.remove_vendor_metadata && ns == GARMIN_GPX_EXT_NS {
        return true;
    }
    if ns == GARMIN_TPX1 || ns == GARMIN_TPX2 {
        if opts.remove_heart_rate && local == "hr" {
            return true;
        }
        if opts.remove_cadence && local == "cad" {
            return true;
        }
        if opts.remove_temperature && local == "atemp" {
            return true;
        }
        if opts.remove_sensors && EXTRA_SENSORS.contains(&local) {
            return true;
        }
    }
    if ns == GARMIN_POWER_NS && opts.remove_power && local == "PowerInWatts" {
        return true;
    }
    if ns == CLUETRUST_NS {
        if opts.remove_heart_rate && local == "hr" {
            return true;
        }
        if opts.remove_cadence && local == "cadence" {
            return true;
        }
        if opts.remove_temperature && local == "temp" {
            return true;
        }
        if opts.remove_sensors && EXTRA_SENSORS.contains(&local) {
            return true;
        }
    }
    if opts.remove_power && local.eq_ignore_ascii_case("power") {
        return true;
    }
    if opts.remove_sensors && EXTRA_SENSORS.contains(&local) {
        return true;
    }
    false
}

fn emit_raw(s: &str, skip_depth: usize, wrappers: &mut [OpenWrapper], out: &mut String) {
    if skip_depth > 0 {
        return;
    }
    if let Some(top) = wrappers.last_mut() {
        top.children_buf.push_str(s);
    } else {
        out.push_str(s);
    }
}

fn emit_text(s: &str, skip_depth: usize, wrappers: &mut [OpenWrapper], out: &mut String) {
    if skip_depth > 0 {
        return;
    }
    if let Some(top) = wrappers.last_mut() {
        if !s.trim().is_empty() {
            top.has_meaningful_content = true;
        }
        top.children_buf.push_str(s);
    } else {
        out.push_str(s);
    }
}

fn emit_meaningful(s: &str, wrappers: &mut [OpenWrapper], out: &mut String) {
    if let Some(top) = wrappers.last_mut() {
        top.has_meaningful_content = true;
        top.children_buf.push_str(s);
    } else {
        out.push_str(s);
    }
}

fn split_qname(qname: &str) -> (&str, &str) {
    if let Some((prefix, local)) = qname.split_once(':') {
        (prefix, local)
    } else {
        ("", qname)
    }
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