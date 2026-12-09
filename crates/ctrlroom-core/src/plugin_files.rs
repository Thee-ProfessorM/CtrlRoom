//! Read-only scan of installed plugin files (VST2, VST3, CLAP, AU, AAX).
//!
//! Shared by the Reason and Pro Tools versions. It only lists files and reads plain text
//! metadata that ships inside plugin bundles (`moduleinfo.json`, `Info.plist`). It never
//! opens, loads or runs a plugin binary, and never writes anything.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PluginFormat {
    #[serde(rename = "VST")]
    Vst2,
    #[serde(rename = "VST3")]
    Vst3,
    #[serde(rename = "CLAP")]
    Clap,
    #[serde(rename = "AU")]
    Au,
    #[serde(rename = "AAX")]
    Aax,
}

impl PluginFormat {
    pub fn label(self) -> &'static str {
        match self {
            PluginFormat::Vst2 => "VST",
            PluginFormat::Vst3 => "VST3",
            PluginFormat::Clap => "CLAP",
            PluginFormat::Au => "AU",
            PluginFormat::Aax => "AAX",
        }
    }
    /// Format from a file or bundle name. `.dll` counts as VST2 (only call this inside VST folders).
    pub fn from_path(p: &Path) -> Option<PluginFormat> {
        let ext = p.extension()?.to_str()?.to_ascii_lowercase();
        Some(match ext.as_str() {
            "vst3" => PluginFormat::Vst3,
            "dll" | "vst" => PluginFormat::Vst2,
            "clap" => PluginFormat::Clap,
            "component" => PluginFormat::Au,
            "aaxplugin" => PluginFormat::Aax,
            _ => return None,
        })
    }
}

/// Instrument or effect, when the metadata says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginRole {
    Instrument,
    Effect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginFile {
    /// Name shown to the user (from metadata, else the file name).
    pub name: String,
    pub vendor: Option<String>,
    pub format: PluginFormat,
    pub path: String,
    pub version: Option<String>,
    pub bundle_id: Option<String>,
    pub role: Option<PluginRole>,
    /// Categories the plugin declares about itself, e.g. VST3 "Fx|EQ" becomes ["Fx", "EQ"].
    pub categories: Vec<String>,
    /// Where each fact came from, in plain words.
    pub evidence: Vec<String>,
}

/// Scan these folders (missing folders are skipped). Does not descend into plugin bundles.
pub fn scan(dirs: &[PathBuf]) -> Vec<PluginFile> {
    let mut out = Vec::new();
    for d in dirs {
        walk(d, 0, &mut out);
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.format.cmp(&b.format)));
    out
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PluginFile>) {
    if depth > 8 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut items: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    items.sort();
    for p in items {
        // Do not follow links: they can loop or point outside the plugin folders.
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if let Some(fmt) = PluginFormat::from_path(&p) {
            out.push(read_plugin(&p, fmt));
        } else if meta.is_dir() {
            walk(&p, depth + 1, out);
        }
    }
}

fn file_stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Read what can be read without running the plugin.
pub fn read_plugin(p: &Path, format: PluginFormat) -> PluginFile {
    let mut pf = PluginFile {
        name: file_stem(p),
        vendor: None,
        format,
        path: p.to_string_lossy().into_owned(),
        version: None,
        bundle_id: None,
        role: None,
        categories: vec![],
        evidence: vec!["Name from the file name".into()],
    };
    if !p.is_dir() {
        return pf;
    }
    let contents = p.join("Contents");
    if format == PluginFormat::Vst3 {
        if let Some(mi) = std::fs::read_to_string(contents.join("Resources").join("moduleinfo.json")).ok().and_then(|t| parse_lenient_json(&t)) {
            apply_moduleinfo(&mut pf, &mi);
        }
    }
    if let Ok(text) = std::fs::read_to_string(contents.join("Info.plist")) {
        apply_plist(&mut pf, &text);
    }
    if pf.vendor.is_none() {
        if let Some(v) = pf.bundle_id.as_deref().and_then(vendor_from_bundle_id) {
            pf.vendor = Some(v);
            pf.evidence.push("Maker guessed from the bundle id".into());
        }
    }
    pf
}

/// `moduleinfo.json` is JSON5-like (comments, trailing commas). Strip those and parse.
pub fn parse_lenient_json(text: &str) -> Option<serde_json::Value> {
    let mut s = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            s.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    s.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                s.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            _ => s.push(c),
        }
    }
    // Remove trailing commas before } or ].
    let mut cleaned = String::with_capacity(s.len());
    let b: Vec<char> = s.chars().collect();
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if in_str {
            cleaned.push(c);
            if c == '\\' && i + 1 < b.len() {
                cleaned.push(b[i + 1]);
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            cleaned.push(c);
        } else if c == ',' {
            let next = b[i + 1..].iter().find(|c| !c.is_whitespace());
            if !matches!(next, Some('}') | Some(']')) {
                cleaned.push(c);
            }
        } else {
            cleaned.push(c);
        }
        i += 1;
    }
    serde_json::from_str(cleaned.trim_start_matches('\u{feff}')).ok()
}

fn apply_moduleinfo(pf: &mut PluginFile, mi: &serde_json::Value) {
    let class = mi
        .get("Classes")
        .and_then(|c| c.as_array())
        .and_then(|a| a.iter().find(|c| c.get("Category").and_then(|v| v.as_str()) == Some("Audio Module Class")));
    if let Some(c) = class {
        if let Some(n) = c.get("Name").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            pf.name = n.trim().to_string();
            pf.evidence = vec!["Name from the plugin's moduleinfo.json".into()];
        }
        if let Some(v) = c.get("Vendor").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            pf.vendor = Some(v.trim().to_string());
        }
        if let Some(v) = c.get("Version").and_then(|v| v.as_str()) {
            pf.version = Some(v.to_string());
        }
        if let Some(sc) = c.get("Sub Categories").and_then(|v| v.as_array()) {
            for s in sc.iter().filter_map(|v| v.as_str()) {
                for part in s.split('|') {
                    let part = part.trim();
                    if !part.is_empty() && !pf.categories.iter().any(|c| c == part) {
                        pf.categories.push(part.to_string());
                    }
                }
            }
        }
    }
    if pf.vendor.is_none() {
        if let Some(v) = mi.pointer("/Factory Info/Vendor").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            pf.vendor = Some(v.trim().to_string());
        }
    }
    if pf.vendor.is_some() {
        pf.evidence.push("Maker from the plugin's moduleinfo.json".into());
    }
    pf.role = role_from_categories(&pf.categories);
}

pub fn role_from_categories(cats: &[String]) -> Option<PluginRole> {
    if cats.iter().any(|c| c.eq_ignore_ascii_case("Instrument") || c.eq_ignore_ascii_case("Synth") || c.eq_ignore_ascii_case("Sampler")) {
        Some(PluginRole::Instrument)
    } else if cats.iter().any(|c| c.eq_ignore_ascii_case("Fx")) {
        Some(PluginRole::Effect)
    } else {
        None
    }
}

/// Very small reader for XML property lists: collects `<key>` / `<string>` pairs at any depth.
/// Binary plists are ignored (they start with `bplist`).
pub fn plist_strings(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if text.starts_with("bplist") {
        return out;
    }
    let mut rest = text;
    while let Some(k0) = rest.find("<key>") {
        let after = &rest[k0 + 5..];
        let Some(k1) = after.find("</key>") else { break };
        let key = xml_unescape(after[..k1].trim());
        let tail = &after[k1 + 6..];
        let trimmed = tail.trim_start();
        if let Some(v) = trimmed.strip_prefix("<string>") {
            if let Some(v1) = v.find("</string>") {
                out.push((key, xml_unescape(v[..v1].trim())));
            }
        }
        rest = tail;
    }
    out
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn apply_plist(pf: &mut PluginFile, text: &str) {
    let kv = plist_strings(text);
    let get = |k: &str| kv.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).filter(|v| !v.is_empty());
    if pf.bundle_id.is_none() {
        pf.bundle_id = get("CFBundleIdentifier");
    }
    if pf.version.is_none() {
        pf.version = get("CFBundleShortVersionString");
    }
    // AU: AudioComponents name is "Maker: Plugin", type aumu = instrument, aufx = effect.
    if pf.format == PluginFormat::Au {
        if let Some(n) = get("name") {
            if let Some((maker, plug)) = n.split_once(':') {
                pf.name = plug.trim().to_string();
                if pf.vendor.is_none() {
                    pf.vendor = Some(maker.trim().to_string());
                }
                pf.evidence = vec!["Name and maker from the plugin's Info.plist".into()];
            }
        }
        match get("type").as_deref() {
            Some("aumu") => pf.role = Some(PluginRole::Instrument),
            Some("aufx") | Some("aumf") => pf.role = Some(PluginRole::Effect),
            _ => {}
        }
        return;
    }
    if pf.evidence.first().is_some_and(|e| e.contains("file name")) {
        if let Some(n) = get("CFBundleName") {
            pf.name = n;
            pf.evidence = vec!["Name from the plugin's Info.plist".into()];
        }
    }
}

/// `com.fabfilter.Pro-Q.4` -> `Fabfilter`. Only a guess, and only from reverse-DNS ids.
pub fn vendor_from_bundle_id(id: &str) -> Option<String> {
    let parts: Vec<&str> = id.split('.').collect();
    if parts.len() < 3 || !matches!(parts[0], "com" | "net" | "org" | "de" | "fr" | "uk" | "co" | "io" | "se" | "ch" | "nl" | "it" | "us") {
        return None;
    }
    let v = parts[1];
    if v.is_empty() || v.eq_ignore_ascii_case("apple") {
        return None;
    }
    let mut c = v.chars();
    Some(c.next()?.to_uppercase().collect::<String>() + c.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_vst3_moduleinfo_au_and_aax_without_running_anything() {
        let t = tempfile::tempdir().unwrap();
        let vst3 = t.path().join("VST3");
        let b = vst3.join("FabFilter").join("FabFilter Pro-Q 4.vst3").join("Contents");
        std::fs::create_dir_all(b.join("Resources")).unwrap();
        std::fs::create_dir_all(b.join("x86_64-win")).unwrap();
        std::fs::write(b.join("x86_64-win").join("FabFilter Pro-Q 4.vst3"), b"binary").unwrap();
        std::fs::write(
            b.join("Resources").join("moduleinfo.json"),
            r#"{
  // comment
  "Name": "FabFilter Pro-Q 4",
  "Factory Info": { "Vendor": "FabFilter", },
  "Classes": [
    { "Category": "Audio Module Class", "Name": "Pro-Q 4", "Vendor": "FabFilter",
      "Version": "4.0.1", "Sub Categories": ["Fx", "EQ"], },
  ],
}"#,
        )
        .unwrap();
        std::fs::write(vst3.join("Serum.vst3"), b"single file vst3").unwrap();
        let au = t.path().join("Components").join("Diva.component").join("Contents");
        std::fs::create_dir_all(&au).unwrap();
        std::fs::write(
            au.join("Info.plist"),
            "<plist><dict><key>CFBundleIdentifier</key><string>com.u-he.Diva</string><key>AudioComponents</key><array><dict><key>name</key><string>u-he: Diva</string><key>type</key><string>aumu</string></dict></array></dict></plist>",
        )
        .unwrap();
        let aax = t.path().join("AAX").join("Pro-L 2.aaxplugin").join("Contents");
        std::fs::create_dir_all(&aax).unwrap();
        std::fs::write(aax.join("Info.plist"), "<key>CFBundleName</key>\n<string>Pro-L 2</string><key>CFBundleIdentifier</key><string>com.fabfilter.Pro-L.AAX.2</string>").unwrap();

        let all = scan(&[t.path().to_path_buf(), t.path().join("missing")]);
        let names: Vec<_> = all.iter().map(|p| (p.name.as_str(), p.format)).collect();
        assert_eq!(names, vec![("Diva", PluginFormat::Au), ("Pro-L 2", PluginFormat::Aax), ("Pro-Q 4", PluginFormat::Vst3), ("Serum", PluginFormat::Vst3)]);
        let q = &all[2];
        assert_eq!(q.vendor.as_deref(), Some("FabFilter"));
        assert_eq!(q.categories, vec!["Fx", "EQ"]);
        assert_eq!(q.role, Some(PluginRole::Effect));
        assert_eq!(all[0].vendor.as_deref(), Some("u-he"));
        assert_eq!(all[0].role, Some(PluginRole::Instrument));
        assert_eq!(all[1].vendor.as_deref(), Some("Fabfilter"));
        assert!(all[3].vendor.is_none(), "no metadata means unknown maker");
    }
}
