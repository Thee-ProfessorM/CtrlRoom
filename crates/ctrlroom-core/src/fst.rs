//! Read the few facts CtrlRoom needs from an FL Studio `.fst` preset: the plugin's name,
//! the maker and the plugin file it points to. Read only. Unknown data is ignored.
//!
//! Layout seen in real files: an `FLhd` header, then `FLdt` with FL Studio events.
//! Event 201 holds FL's internal plugin name ("Fruity Wrapper" for third party plugins),
//! event 203 the name shown in FL Studio, and event 213 the wrapper data. Inside the
//! wrapper data, fields are `u32 id`, `u64 length`, bytes. Id 0x36 is the plugin name,
//! 0x37 the plugin file path and 0x38 the vendor.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FstInfo {
    /// FL Studio's internal plugin name, e.g. "Fruity Wrapper" or "Fruity Limiter".
    pub internal: Option<String>,
    /// Name shown in FL Studio.
    pub display: Option<String>,
    /// Plugin name stored by the wrapper, e.g. "FabFilter Pro-Q 4".
    pub plugin_name: Option<String>,
    /// Plugin file the preset loads (only read, never opened).
    pub path: Option<String>,
    pub vendor: Option<String>,
    /// VST, VST3, CLAP or Native.
    pub format: Option<String>,
}

impl FstInfo {
    pub fn is_empty(&self) -> bool {
        *self == FstInfo::default()
    }
    /// A native FL Studio plugin (not loaded through the wrapper).
    pub fn is_native(&self) -> bool {
        (self.internal.is_some() || self.display.is_some())
            && !self.internal.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("Fruity Wrapper"))
            && self.path.is_none()
            && self.plugin_name.is_none()
    }
}

pub(crate) fn utf16(b: &[u8]) -> Option<String> {
    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|u| *u != 0).collect();
    let s = String::from_utf16_lossy(&units).trim().to_string();
    (!s.is_empty()).then_some(s)
}

pub(crate) fn clean_text(b: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(b).ok()?.trim_matches(char::from(0)).trim();
    if s.is_empty() || s.chars().any(|c| c.is_control()) {
        return None;
    }
    Some(s.to_string())
}

/// Look for `u32 id` + `u64 len` + text fields in the wrapper data.
fn wrapper_fields(p: &[u8], info: &mut FstInfo) {
    let mut i = 0;
    while i + 12 <= p.len() {
        let id = u32::from_le_bytes(p[i..i + 4].try_into().unwrap());
        if matches!(id, 0x36..=0x38) {
            let len = u64::from_le_bytes(p[i + 4..i + 12].try_into().unwrap()) as usize;
            if len > 0 && len <= 2048 && i + 12 + len <= p.len() {
                if let Some(text) = clean_text(&p[i + 12..i + 12 + len]) {
                    let slot = match id {
                        0x36 => &mut info.plugin_name,
                        0x37 => &mut info.path,
                        _ => &mut info.vendor,
                    };
                    if slot.is_none() {
                        *slot = Some(text);
                    }
                    i += 12 + len;
                    continue;
                }
            }
        }
        i += 1;
    }
}

fn format_from_path(path: &str) -> Option<String> {
    let l = path.to_lowercase();
    let l = l.trim_end_matches(['\\', '/']);
    if l.ends_with(".vst3") {
        Some("VST3".into())
    } else if l.ends_with(".clap") {
        Some("CLAP".into())
    } else if l.ends_with(".dll") || l.ends_with(".vst") {
        Some("VST".into())
    } else if l.ends_with(".component") {
        Some("AU".into())
    } else {
        None
    }
}

pub fn parse(bytes: &[u8]) -> FstInfo {
    let mut info = FstInfo::default();
    if bytes.len() < 22 || &bytes[0..4] != b"FLhd" {
        return info;
    }
    let hlen = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let mut i = 8 + hlen;
    if i + 8 > bytes.len() || &bytes[i..i + 4] != b"FLdt" {
        return info;
    }
    i += 8;
    while i < bytes.len() {
        let id = bytes[i];
        i += 1;
        let size = match id {
            0..=63 => 1,
            64..=127 => 2,
            128..=191 => 4,
            _ => {
                let mut len = 0usize;
                let mut shift = 0;
                loop {
                    let Some(&b) = bytes.get(i) else { return finish(info) };
                    i += 1;
                    len |= ((b & 0x7f) as usize) << shift;
                    shift += 7;
                    if b & 0x80 == 0 || shift > 28 {
                        break;
                    }
                }
                len
            }
        };
        let end = (i + size).min(bytes.len());
        let data = &bytes[i..end];
        match id {
            201 => info.internal = info.internal.take().or_else(|| utf16(data)),
            203 => info.display = info.display.take().or_else(|| utf16(data)),
            212 | 213 => wrapper_fields(data, &mut info),
            _ => {}
        }
        i = end;
    }
    // Newer FL Studio versions add events this reader does not know the size of.
    // If the strict read found nothing, look for the name events directly.
    if info.internal.is_none() && info.display.is_none() {
        scan_names(bytes, &mut info);
    }
    if info.path.is_none() && info.vendor.is_none() {
        wrapper_fields(bytes, &mut info);
    }
    finish(info)
}

/// Find event 201/203 (UTF-16 text with a one byte length) anywhere in the file.
fn scan_names(b: &[u8], info: &mut FstInfo) {
    let mut i = 0;
    while i + 2 < b.len() {
        let id = b[i];
        if id == 201 || id == 203 {
            let len = b[i + 1] as usize;
            if len >= 4 && len % 2 == 0 && len < 128 && i + 2 + len <= b.len() {
                let data = &b[i + 2..i + 2 + len];
                let printable = data.chunks_exact(2).take_while(|c| c != &[0, 0]).all(|c| c[1] == 0 && (0x20..0x7f).contains(&c[0]));
                if data.ends_with(&[0, 0]) && printable {
                    if let Some(t) = utf16(data) {
                        let slot = if id == 201 { &mut info.internal } else { &mut info.display };
                        if slot.is_none() {
                            *slot = Some(t);
                        }
                        i += 2 + len;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
}

fn finish(mut info: FstInfo) -> FstInfo {
    info.format = match &info.path {
        Some(p) => format_from_path(p),
        None if info.is_native() => Some("Native".into()),
        None => None,
    };
    if info.is_native() && info.vendor.is_none() {
        info.vendor = Some("Image-Line".into());
    }
    info
}

/// Build a minimal `.fst` like the ones FL Studio writes. Used for synthetic data and tests.
pub fn build(display: &str, plugin_name: Option<&str>, path: Option<&str>, vendor: Option<&str>) -> Vec<u8> {
    fn text16(id: u8, s: &str, out: &mut Vec<u8>) {
        let mut b: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        b.extend([0, 0]);
        out.push(id);
        let mut n = b.len();
        loop {
            let byte = (n & 0x7f) as u8;
            n >>= 7;
            out.push(if n > 0 { byte | 0x80 } else { byte });
            if n == 0 {
                break;
            }
        }
        out.extend(b);
    }
    let mut ev = Vec::new();
    let wrapped = path.is_some();
    text16(201, if wrapped { "Fruity Wrapper" } else { display }, &mut ev);
    text16(203, display, &mut ev);
    if wrapped {
        let mut p = Vec::new();
        p.extend(8u32.to_le_bytes());
        p.extend(2u32.to_le_bytes());
        for (id, v) in [(0x36u32, plugin_name), (0x37, path), (0x38, vendor)] {
            if let Some(v) = v {
                p.extend(id.to_le_bytes());
                p.extend((v.len() as u64).to_le_bytes());
                p.extend(v.as_bytes());
            }
        }
        ev.push(213);
        let mut n = p.len();
        loop {
            let byte = (n & 0x7f) as u8;
            n >>= 7;
            ev.push(if n > 0 { byte | 0x80 } else { byte });
            if n == 0 {
                break;
            }
        }
        ev.extend(p);
    }
    let mut out = b"FLhd".to_vec();
    out.extend(6u32.to_le_bytes());
    out.extend([0, 0, 2, 0, 0x30, 0]);
    out.extend(b"FLdt");
    out.extend((ev.len() as u32).to_le_bytes());
    out.extend(ev);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_wrapper_fields() {
        let b = build("Pro-Q 4", Some("FabFilter Pro-Q 4"), Some(r"C:\Program Files\Common Files\VST3\FabFilter\FabFilter Pro-Q 4.vst3"), Some("FabFilter"));
        let i = parse(&b);
        assert_eq!(i.display.as_deref(), Some("Pro-Q 4"));
        assert_eq!(i.internal.as_deref(), Some("Fruity Wrapper"));
        assert_eq!(i.plugin_name.as_deref(), Some("FabFilter Pro-Q 4"));
        assert_eq!(i.vendor.as_deref(), Some("FabFilter"));
        assert_eq!(i.format.as_deref(), Some("VST3"));
    }

    #[test]
    fn mac_paths() {
        let f = |p: &str| parse(&build("X", Some("X"), Some(p), Some("V"))).format;
        assert_eq!(f("/Library/Audio/Plug-Ins/Components/Serum.component").as_deref(), Some("AU"));
        assert_eq!(f("/Library/Audio/Plug-Ins/VST/Serum.vst").as_deref(), Some("VST"));
        assert_eq!(f("/Library/Audio/Plug-Ins/VST3/Serum.vst3/").as_deref(), Some("VST3"));
    }

    #[test]
    fn native_plugin() {
        let i = parse(&build("Fruity Limiter", None, None, None));
        assert!(i.is_native());
        assert_eq!(i.vendor.as_deref(), Some("Image-Line"));
        assert_eq!(i.format.as_deref(), Some("Native"));
    }

    #[test]
    fn garbage_is_empty() {
        assert!(parse(b"not an fst file at all").is_empty());
        assert!(parse(b"FLhd\x06\0\0\0").is_empty());
    }
}
