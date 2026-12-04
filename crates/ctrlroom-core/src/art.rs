//! Plugin pictures, like box art for a game library.
//!
//! Two sources:
//! - On the PC: VST3 bundles may ship pictures in `Contents/Resources/Snapshots`
//!   (part of the VST3 standard). CtrlRoom only reads these files. It never runs,
//!   moves or changes a plugin.
//! - Online, only when the user asks and approves each picture: this module builds the
//!   search and reads the results page. The network call itself lives in the app.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Largest picture CtrlRoom will save, in bytes.
pub const MAX_IMAGE_BYTES: usize = 12 * 1024 * 1024;

/// Pictures shipped inside a VST3 bundle, best (largest) first.
/// `plugin_path` is the path FL Studio stored in the preset, for example
/// `C:\Program Files\Common Files\VST3\FabFilter\FabFilter Pro-Q 4.vst3` or
/// `...\X.vst3\Contents\x86_64-win\X.vst3`.
pub fn vst3_snapshots(plugin_path: &str) -> Vec<PathBuf> {
    let Some(root) = vst3_bundle_root(plugin_path) else { return Vec::new() };
    let dir = root.join("Contents").join("Resources").join("Snapshots");
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut found: Vec<(u64, PathBuf)> = rd
        .flatten()
        .filter(|d| d.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|d| d.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .map(|p| (std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0), p))
        .filter(|(len, _)| *len > 0 && (*len as usize) <= MAX_IMAGE_BYTES)
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|(_, p)| p).collect()
}

/// The outer `.vst3` folder of a plugin path, if the path names one.
pub fn vst3_bundle_root(plugin_path: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = plugin_path.split(['\\', '/']).collect();
    let i = parts.iter().position(|p| p.to_ascii_lowercase().ends_with(".vst3"))?;
    let mut s = parts[..=i].join(std::path::MAIN_SEPARATOR_STR);
    if s.is_empty() || (plugin_path.starts_with('/') && !s.starts_with('/')) {
        s.insert(0, '/');
    }
    let p = PathBuf::from(s);
    p.is_dir().then_some(p)
}

/// One picture found online, shown to the user before anything is saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    /// Full size picture.
    pub image_url: String,
    /// Small preview, if the search gave one.
    pub preview_url: Option<String>,
    /// The page the picture comes from.
    pub page_url: Option<String>,
    pub title: Option<String>,
    pub source: String,
}

/// Words to search for: maker and plugin name, without repeating the maker.
pub fn search_query(display_name: &str, manufacturer: Option<&str>) -> String {
    let name = display_name.trim();
    let mut q = String::new();
    if let Some(m) = manufacturer.map(str::trim).filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case("unknown")) {
        if !name.to_lowercase().starts_with(&m.to_lowercase()) {
            q.push_str(m);
            q.push(' ');
        }
    }
    q.push_str(name);
    q.push_str(" plugin");
    q
}

/// Bing image search page for a query.
pub fn bing_images_url(query: &str) -> String {
    format!("https://www.bing.com/images/search?q={}&form=HDRSC3&first=1", url_encode(query))
}

/// Read picture results from a Bing image search page. Each result carries a small JSON
/// blob in an `m="..."` attribute with `murl` (picture), `turl` (preview) and `purl` (page).
pub fn parse_bing_images(html: &str, max: usize) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    for chunk in html.split(" m=\"").skip(1) {
        let Some(end) = chunk.find('"') else { continue };
        let raw = html_unescape(&chunk[..end]);
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else { continue };
        let get = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string).filter(|s| is_http(s));
        let Some(image_url) = get("murl") else { continue };
        if out.iter().any(|c| c.image_url == image_url) {
            continue;
        }
        out.push(Candidate {
            image_url,
            preview_url: get("turl"),
            page_url: get("purl"),
            title: v.get("t").and_then(|x| x.as_str()).map(|s| html_unescape(s).trim().to_string()).filter(|s| !s.is_empty()),
            source: "Bing Images".into(),
        });
        if out.len() >= max {
            break;
        }
    }
    out
}

/// Check the first bytes and return the file extension for a supported picture.
pub fn image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

pub fn is_http(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

fn url_encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            b' ' => o.push('+'),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

fn html_unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_skips_repeated_maker() {
        assert_eq!(search_query("Pro-Q 4", Some("FabFilter")), "FabFilter Pro-Q 4 plugin");
        assert_eq!(search_query("FabFilter Pro-Q 4", Some("FabFilter")), "FabFilter Pro-Q 4 plugin");
        assert_eq!(search_query("Serum", None), "Serum plugin");
        assert!(bing_images_url("A&B c").contains("q=A%26B+c"));
    }

    #[test]
    fn reads_bing_results() {
        let html = r##"<a class="iusc" m="{&quot;purl&quot;:&quot;https://maker.example/proq&quot;,&quot;murl&quot;:&quot;https://maker.example/img/proq.png&quot;,&quot;turl&quot;:&quot;https://tse1.mm.bing.net/th?id=1&quot;,&quot;t&quot;:&quot;Pro-Q 4 &amp; more&quot;}" href="#">x</a>
        <a class="iusc" m="{&quot;murl&quot;:&quot;https://maker.example/img/proq.png&quot;}">dup</a>
        <a class="iusc" m="{&quot;murl&quot;:&quot;javascript:alert(1)&quot;}">bad</a>
        <a class="iusc" m="{&quot;murl&quot;:&quot;https://b.example/2.jpg&quot;}">2</a>"##;
        let c = parse_bing_images(html, 10);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].image_url, "https://maker.example/img/proq.png");
        assert_eq!(c[0].preview_url.as_deref(), Some("https://tse1.mm.bing.net/th?id=1"));
        assert_eq!(c[0].title.as_deref(), Some("Pro-Q 4 & more"));
        assert_eq!(c[1].image_url, "https://b.example/2.jpg");
        assert_eq!(parse_bing_images(html, 1).len(), 1);
        assert!(parse_bing_images("<html>nothing</html>", 5).is_empty());
    }

    #[test]
    fn finds_vst3_snapshots() {
        let t = tempfile::tempdir().unwrap();
        let bundle = t.path().join("VST3").join("Maker").join("Thing.vst3");
        let snaps = bundle.join("Contents").join("Resources").join("Snapshots");
        std::fs::create_dir_all(&snaps).unwrap();
        std::fs::create_dir_all(bundle.join("Contents").join("x86_64-win")).unwrap();
        std::fs::write(snaps.join("ABC_snapshot.png"), [0x89, b'P', b'N', b'G', 1]).unwrap();
        std::fs::write(snaps.join("ABC_snapshot_2.0x.png"), [0x89, b'P', b'N', b'G', 1, 2, 3, 4]).unwrap();
        std::fs::write(snaps.join("notes.txt"), "x").unwrap();
        let inner = bundle.join("Contents").join("x86_64-win").join("Thing.vst3");
        for p in [bundle.to_string_lossy().to_string(), inner.to_string_lossy().to_string()] {
            let s = vst3_snapshots(&p);
            assert_eq!(s.len(), 2, "{p}");
            assert!(s[0].ends_with("ABC_snapshot_2.0x.png"));
        }
        assert!(vst3_snapshots(&t.path().join("none.dll").to_string_lossy()).is_empty());
        assert!(vst3_snapshots("").is_empty());
    }

    #[test]
    fn checks_picture_bytes() {
        assert_eq!(image_ext(&[0x89, b'P', b'N', b'G', 0]), Some("png"));
        assert_eq!(image_ext(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(image_ext(b"<html>"), None);
    }
}
