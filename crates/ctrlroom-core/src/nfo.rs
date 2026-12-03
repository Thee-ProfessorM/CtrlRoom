//! Reader for FL Studio `.nfo` files: plain `key=value` lines.
//!
//! Known keys seen in FL Studio's Installed inventory include `ps_name`,
//! `ps_file_vendorname_0` and `ps_file_type_0`. CtrlRoom keeps every key it finds and
//! never writes `.nfo` files.

use std::collections::BTreeMap;

/// Decode bytes that may be UTF-8 (with or without BOM), UTF-16 LE/BE, or Windows-1252.
pub fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        // Fall back to Latin-1 style decoding, which never fails.
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

pub fn parse(bytes: &[u8]) -> BTreeMap<String, String> {
    let text = decode_text(bytes);
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_matches(|c: char| c == '\r' || c == '\0' || c.is_whitespace());
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            if !k.is_empty() {
                out.insert(k.to_string(), v.trim().to_string());
            }
        }
    }
    out
}

/// Pick the first non-empty value among several keys.
pub fn first<'a>(nfo: &'a BTreeMap<String, String>, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .filter_map(|k| nfo.get(*k))
        .map(|s| s.as_str())
        .find(|s| !s.trim().is_empty())
}

pub fn name(nfo: &BTreeMap<String, String>) -> Option<&str> {
    first(nfo, &["ps_name", "ps_file_name_0", "name"])
}

pub fn vendor(nfo: &BTreeMap<String, String>) -> Option<&str> {
    first(nfo, &["ps_file_vendorname_0", "ps_vendorname", "vendor"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_key_values() {
        let m = parse(b"ps_name=Pro-Q 4\r\nps_file_vendorname_0=FabFilter\r\nps_file_type_0=0\r\n");
        assert_eq!(name(&m), Some("Pro-Q 4"));
        assert_eq!(vendor(&m), Some("FabFilter"));
    }

    #[test]
    fn parses_utf16() {
        let s = "ps_name=Vérb\r\n";
        let mut b = vec![0xFF, 0xFE];
        for u in s.encode_utf16() {
            b.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(name(&parse(&b)), Some("Vérb"));
    }

    #[test]
    fn ignores_garbage() {
        let m = parse(&[0x00, 0xFF, 0x10, b'\n', b'=', b'x']);
        assert!(m.is_empty());
    }
}
