//! Reading AAX plugin bundles without loading them.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Facts read from one `.aaxplugin` bundle.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AaxBundle {
    /// Bundle folder name without `.aaxplugin`.
    pub name: String,
    /// Product name from the bundle, when it differs from the folder name.
    pub product: Option<String>,
    pub vendor: Option<String>,
    pub version: Option<String>,
    pub bundle_id: Option<String>,
    pub path: String,
    /// Sub folder inside Plug-Ins the user (or an installer) put it in, with `/` separators.
    pub subfolder: Option<String>,
}

impl AaxBundle {
    /// Shells hold many plugins in one bundle (Waves).
    pub fn is_shell(&self) -> bool {
        self.name.to_lowercase().starts_with("waveshell")
    }
}

fn is_bundle(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("aaxplugin"))
}

/// Every `.aaxplugin` bundle under `root` (sub folders too, never inside a bundle).
pub fn find_bundles(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(root, 0, &mut out);
    out.sort();
    out
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 5 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(meta) = fs::symlink_metadata(&p) else { continue };
        if meta.file_type().is_symlink() {
            // Follow links to bundles only, never walk linked trees.
            if is_bundle(&p) && p.is_dir() {
                out.push(p);
            }
            continue;
        }
        if !meta.is_dir() {
            continue;
        }
        if is_bundle(&p) {
            out.push(p);
        } else {
            walk(&p, depth + 1, out);
        }
    }
}

/// Read what a bundle says about itself. Missing facts stay `None`.
pub fn read_bundle(bundle: &Path, root: &Path) -> AaxBundle {
    let name = bundle.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let subfolder = bundle
        .parent()
        .and_then(|p| p.strip_prefix(root).ok())
        .map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"))
        .filter(|s| !s.is_empty());
    let mut b = AaxBundle { name: name.clone(), path: bundle.to_string_lossy().into_owned(), subfolder, ..Default::default() };

    let contents = bundle.join("Contents");
    if let Ok(bytes) = fs::read(contents.join("Info.plist")) {
        let get = |k: &str| plist_string(&bytes, k);
        b.bundle_id = get("CFBundleIdentifier");
        b.version = get("CFBundleShortVersionString").or_else(|| get("CFBundleVersion"));
        let product = get("CFBundleName").or_else(|| get("CFBundleDisplayName"));
        b.product = product.filter(|p| !p.eq_ignore_ascii_case(&name) && !p.trim().is_empty());
        b.vendor = get("NSHumanReadableCopyright").or_else(|| get("CFBundleGetInfoString")).and_then(|c| vendor_from_copyright(&c));
    }
    // Windows: version block inside the plugin file (read as bytes only).
    if let Some(bin) = windows_binary(&contents, &name) {
        let v = version_strings(&bin, &["CompanyName", "ProductName", "FileVersion", "ProductVersion"]);
        if b.vendor.is_none() {
            b.vendor = v[0].clone().filter(|s| !s.trim().is_empty());
        }
        if b.product.is_none() {
            b.product = v[1].clone().filter(|p| !p.eq_ignore_ascii_case(&name) && !p.trim().is_empty());
        }
        if b.version.is_none() {
            b.version = v[3].clone().or_else(|| v[2].clone());
        }
    }
    if b.vendor.is_none() {
        b.vendor = b.bundle_id.as_deref().and_then(vendor_from_bundle_id);
    }
    b
}

fn windows_binary(contents: &Path, name: &str) -> Option<PathBuf> {
    for arch in ["x64", "Win64", "ARM64EC", "arm64"] {
        let dir = contents.join(arch);
        let exact = dir.join(format!("{name}.aaxplugin"));
        if exact.is_file() {
            return Some(exact);
        }
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() && is_bundle(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// `<key>K</key><string>V</string>` from an XML plist. Binary plists return `None`.
pub fn plist_string(bytes: &[u8], key: &str) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let k = format!("<key>{key}</key>");
    let at = text.find(&k)? + k.len();
    let rest = text[at..].trim_start();
    let rest = rest.strip_prefix("<string>")?;
    let end = rest.find("</string>")?;
    let v = xml_unescape(rest[..end].trim());
    (!v.is_empty()).then_some(v)
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#169;", "©").replace("&amp;", "&")
}

/// "© 2024 FabFilter. All rights reserved." -> "FabFilter".
pub fn vendor_from_copyright(s: &str) -> Option<String> {
    let mut t = s.replace("(c)", " ").replace("(C)", " ").replace('©', " ");
    for cut in ["All rights reserved", "all rights reserved", "All Rights Reserved"] {
        if let Some(i) = t.find(cut) {
            t.truncate(i);
        }
    }
    let words: Vec<&str> = t
        .split_whitespace()
        .filter(|w| !w.eq_ignore_ascii_case("copyright"))
        .filter(|w| !w.trim_matches(|c: char| c == ',' || c == '.' || c == '-').chars().all(|c| c.is_ascii_digit() || c == '-'))
        .collect();
    let v = words.join(" ");
    let v = v.trim_matches(|c: char| c == ',' || c == '.' || c.is_whitespace()).to_string();
    (v.len() >= 2 && v.len() <= 60).then_some(v)
}

/// "com.fabfilter.Pro-Q.AAX" -> "Fabfilter". Weak, used last.
pub fn vendor_from_bundle_id(id: &str) -> Option<String> {
    let mut parts = id.split('.');
    let first = parts.next()?;
    if !["com", "net", "org", "de", "fr", "uk", "co", "io", "audio"].contains(&first.to_lowercase().as_str()) {
        return None;
    }
    let v = parts.next()?;
    if v.is_empty() {
        return None;
    }
    let mut c = v.chars();
    Some(c.next()?.to_uppercase().chain(c).collect())
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
}

/// Read named strings from the Windows version block of a file, as bytes. The file is
/// streamed, never loaded or run. Stops after 512 MB.
pub fn version_strings(path: &Path, keys: &[&str]) -> Vec<Option<String>> {
    let mut out = vec![None; keys.len()];
    let Ok(mut f) = fs::File::open(path) else { return out };
    let pats: Vec<Vec<u8>> = keys.iter().map(|k| {
        let mut p = utf16(k);
        p.extend_from_slice(&[0, 0]);
        p
    }).collect();
    const CHUNK: usize = 4 << 20;
    const KEEP: usize = 1024;
    let mut buf: Vec<u8> = Vec::new();
    let mut read_total = 0usize;
    let mut chunk = vec![0u8; CHUNK];
    loop {
        let n = match f.read(&mut chunk) {
            Ok(0) | Err(_) => 0,
            Ok(n) => n,
        };
        buf.extend_from_slice(&chunk[..n]);
        read_total += n;
        for (i, p) in pats.iter().enumerate() {
            if out[i].is_none() {
                out[i] = find_version_value(&buf, p);
            }
        }
        if n == 0 || out.iter().all(|o| o.is_some()) || read_total > 512 << 20 {
            break;
        }
        if buf.len() > KEEP {
            buf.drain(..buf.len() - KEEP);
        }
    }
    out
}

/// `String` struct of VS_VERSIONINFO: wLength, wValueLength, wType, key (UTF-16 + NUL),
/// padding to 4 bytes, value (UTF-16, wValueLength words including NUL).
fn find_version_value(buf: &[u8], pat: &[u8]) -> Option<String> {
    let mut from = 0;
    while let Some(off) = find(&buf[from..], pat) {
        let pos = from + off;
        from = pos + 2;
        if pos < 6 {
            continue;
        }
        let start = pos - 6;
        let w_len = u16::from_le_bytes([buf[start], buf[start + 1]]) as usize;
        let v_len = u16::from_le_bytes([buf[start + 2], buf[start + 3]]) as usize;
        let w_type = u16::from_le_bytes([buf[start + 4], buf[start + 5]]);
        if w_type != 1 || v_len == 0 || w_len < 6 + pat.len() || v_len > 512 {
            continue;
        }
        let mut vstart = pos + pat.len();
        while (vstart - start) % 4 != 0 {
            vstart += 1;
        }
        let vend = vstart + v_len * 2;
        if vend > buf.len() {
            continue;
        }
        let units: Vec<u16> = buf[vstart..vend].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
        let s = String::from_utf16_lossy(&units).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Build a version block string the way Windows stores it (for tests).
pub fn test_version_string(key: &str, value: &str) -> Vec<u8> {
    let k = utf16(key);
    let mut v = utf16(value);
    v.extend_from_slice(&[0, 0]);
    let mut body = Vec::new();
    body.extend_from_slice(&k);
    body.extend_from_slice(&[0, 0]);
    while (6 + body.len()) % 4 != 0 {
        body.push(0);
    }
    let v_words = (v.len() / 2) as u16;
    body.extend_from_slice(&v);
    let total = (6 + body.len()) as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&v_words.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&body);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}
