//! CtrlRoom for Reason (Reason Studios).
//!
//! How Reason organizes plugins (checked against the Reason 13 manual and Reason Studios
//! help pages, 2026-12):
//! - There are no plugin folders to move. The Device Palette groups devices into Instruments,
//!   Effects, Utilities and Players, then by maker. Since Reason 13.1 you can add Categories,
//!   your own Tags, and the built-in Favorite and Hidden tags to any device or plugin.
//! - Those device tags live in one file: `Music/Reason Studios/Metadata/rs_user_device_metadata.json`.
//!   Browser tags for patches and samples are in `rs_user_metadata.dat` next to it.
//! - Reason scans VST2 and VST3 from the standard plugin folders (see [`vst_dirs`]).
//!
//! So the Reason version works like this: scan the installed plugins (read only), sort them
//! with the same rules and corrections as the FL Studio version, then turn the result into
//! device tags. The exact layout of `rs_user_device_metadata.json` is not documented, so
//! writing it stays switched off until a real copy has been read (read only) and the format
//! confirmed. [`inspect_metadata`] does that read-only check.

use crate::classify::{self, Rules};
use crate::model::*;
use crate::plugin_files::{self, PluginFile, PluginFormat, PluginRole};
use crate::util::{normalize_name, now_iso};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const METADATA_DIR: &str = "Metadata";
pub const DEVICE_METADATA_FILE: &str = "rs_user_device_metadata.json";
pub const BROWSER_METADATA_FILE: &str = "rs_user_metadata.dat";

/// Reason's user folder: `Music/Reason Studios` on both Windows and Mac.
pub fn default_root() -> Option<PathBuf> {
    dirs::audio_dir().or_else(|| dirs::home_dir().map(|h| h.join("Music"))).map(|m| m.join("Reason Studios"))
}

pub fn device_metadata_path(root: &Path) -> PathBuf {
    root.join(METADATA_DIR).join(DEVICE_METADATA_FILE)
}

/// The folders Reason scans for VST plugins on this computer.
pub fn vst_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        let cf = std::env::var_os("CommonProgramFiles").map(PathBuf::from).unwrap_or_else(|| pf.join("Common Files"));
        v.push(cf.join("VST3"));
        v.push(cf.join("VST2"));
        v.push(cf.join("Steinberg").join("VST2"));
        v.push(pf.join("VSTPlugins"));
        v.push(pf.join("Steinberg").join("VSTPlugins"));
    } else {
        for base in [Some(PathBuf::from("/")), dirs::home_dir()].into_iter().flatten() {
            let pl = base.join("Library").join("Audio").join("Plug-Ins");
            v.push(pl.join("VST3"));
            v.push(pl.join("VST"));
        }
    }
    v
}

/// Turn a plugin's own description into instrument or effect. When the plugin does not say,
/// CtrlRoom's library decides, and failing that it is treated as an effect (noted in reasons).
fn kind_for(rules: &Rules, p: &PluginFile) -> (Kind, bool) {
    match p.role {
        Some(PluginRole::Instrument) => (Kind::Generator, true),
        Some(PluginRole::Effect) => (Kind::Effect, true),
        None => {
            let names = vec![p.name.clone()];
            let g = classify::match_rule(rules, Kind::Generator, &names).filter(|r| r.kind == Some(Kind::Generator));
            if g.is_some() {
                (Kind::Generator, true)
            } else {
                (Kind::Effect, classify::match_rule(rules, Kind::Effect, &names).is_some())
            }
        }
    }
}

/// Scan Reason's plugins from the standard folders. `root` is Reason's user folder.
pub fn scan(root: &Path) -> Result<Inventory> {
    scan_with(root, &vst_dirs(), &Rules::bundled()?)
}

/// Same as [`scan`] with explicit plugin folders (used by tests).
pub fn scan_with(root: &Path, dirs: &[PathBuf], rules: &Rules) -> Result<Inventory> {
    let found = plugin_files::scan(dirs);
    let mut problems = Vec::new();
    if !root.exists() {
        problems.push(Problem {
            path: root.to_string_lossy().into_owned(),
            message: "Reason's user folder was not found. Plugins are still listed, but tags cannot be saved for Reason yet.".into(),
            blocking: false,
        });
    }

    // Reason only loads VST2 and VST3. Skip other formats found in shared folders.
    let usable: Vec<&PluginFile> = found.iter().filter(|p| matches!(p.format, PluginFormat::Vst2 | PluginFormat::Vst3)).collect();

    let mut installed = Vec::new();
    // One entry per plugin and kind. VST3 wins over VST2, like Reason's "Hide VST2 Duplicates".
    let mut groups: BTreeMap<(Kind, String), Vec<(&PluginFile, bool)>> = BTreeMap::new();
    for p in &usable {
        let (kind, sure) = kind_for(rules, p);
        let mut nfo = BTreeMap::new();
        if !p.categories.is_empty() {
            nfo.insert("plugin_categories".to_string(), p.categories.join("|"));
        }
        nfo.insert("path".to_string(), p.path.clone());
        installed.push(InstalledPlugin {
            name: p.name.clone(),
            vendor: p.vendor.clone(),
            kind: Some(kind),
            format: Some(p.format.label().to_string()),
            rel_path: p.path.clone(),
            nfo,
        });
        groups.entry((kind, normalize_name(&p.name))).or_default().push((p, sure));
    }

    let mut entries = Vec::new();
    let mut used_ids: HashMap<String, usize> = HashMap::new();
    for ((kind, _), mut list) in groups {
        list.sort_by_key(|(p, _)| if p.format == PluginFormat::Vst3 { 0 } else { 1 });
        let (best, sure) = list[0];
        let base = format!("rs:{}:{}", kind.key(), best.name.to_lowercase());
        let n = used_ids.entry(base.clone()).or_default();
        *n += 1;
        let id = if *n == 1 { base } else { format!("{base}#{n}") };
        if !sure {
            problems.push(Problem {
                path: best.path.clone(),
                message: format!("\"{}\" does not say if it is an instrument or an effect. Listed as an effect until you change it.", best.name),
                blocking: false,
            });
        }
        let mut nfo = BTreeMap::new();
        nfo.insert("formats".to_string(), list.iter().map(|(p, _)| p.format.label()).collect::<Vec<_>>().join(", "));
        nfo.insert("path".to_string(), best.path.clone());
        entries.push(Entry {
            id,
            kind,
            stem: best.name.clone(),
            rel_dir: kind.folder().to_string(),
            files: vec![],
            has_preset: false,
            thumbnail: None,
            nfo,
            unknown_extensions: vec![],
            total_size: 0,
            fst: None,
        });
    }

    Ok(Inventory {
        root: root.to_string_lossy().into_owned(),
        entries,
        installed,
        loose_files: vec![],
        problems,
        installed_fingerprint: String::new(),
        installed_file_count: usable.len(),
        scanned_at: now_iso(),
    })
}

/// What CtrlRoom can tell about Reason's device tag file without changing it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataSummary {
    pub path: String,
    pub exists: bool,
    pub size: u64,
    pub valid_json: bool,
    /// Shape of the file: top level keys and the type of each value, never the values.
    pub shape: Vec<String>,
}

/// Read-only look at `rs_user_device_metadata.json`. Used to learn its format safely.
pub fn inspect_metadata(root: &Path) -> MetadataSummary {
    let path = device_metadata_path(root);
    let mut s = MetadataSummary { path: path.to_string_lossy().into_owned(), exists: false, size: 0, valid_json: false, shape: vec![] };
    let Ok(bytes) = std::fs::read(&path) else { return s };
    s.exists = true;
    s.size = bytes.len() as u64;
    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) {
        s.valid_json = true;
        describe(&v, "", 0, &mut s.shape);
    }
    s
}

fn describe(v: &serde_json::Value, at: &str, depth: usize, out: &mut Vec<String>) {
    use serde_json::Value::*;
    let t = match v {
        Null => "null",
        Bool(_) => "true/false",
        Number(_) => "number",
        String(_) => "text",
        Array(_) => "list",
        Object(_) => "group",
    };
    let label = if at.is_empty() { "(top)".to_string() } else { at.to_string() };
    match v {
        Array(a) => {
            out.push(format!("{label}: list of {}", a.len()));
            if let Some(first) = a.first() {
                if depth < 4 {
                    describe(first, &format!("{label}[0]"), depth + 1, out);
                }
            }
        }
        Object(m) => {
            out.push(format!("{label}: group of {}", m.len()));
            if depth < 4 {
                // Keys of a group with many members are usually device ids: show one only.
                let take = if m.len() > 12 { 1 } else { m.len() };
                for (k, child) in m.iter().take(take) {
                    let key = if m.len() > 12 { "<id>" } else { k.as_str() };
                    let p = if at.is_empty() { key.to_string() } else { format!("{at}.{key}") };
                    describe(child, &p, depth + 1, out);
                }
            }
        }
        _ => out.push(format!("{label}: {t}")),
    }
}

/// The tags CtrlRoom would give one Reason device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceTags {
    pub entry_id: String,
    pub name: String,
    pub maker: Option<String>,
    pub formats: String,
    pub kind: Kind,
    /// Your category, used as a Reason tag (e.g. "EQ"). None when unknown.
    pub category_tag: Option<String>,
    pub favorite: bool,
    pub hidden: bool,
    pub extra_tags: Vec<String>,
}

/// Preview of what would be tagged in Reason. Nothing is written.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagPreview {
    pub devices: Vec<DeviceTags>,
    /// Tag name and how many devices get it.
    pub tag_counts: Vec<(String, usize)>,
    pub uncategorized: usize,
}

pub fn preview(inv: &Inventory, classes: &[Classification]) -> TagPreview {
    let by_id: HashMap<&str, &Entry> = inv.entries.iter().map(|e| (e.id.as_str(), e)).collect();
    let mut devices = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut uncategorized = 0;
    for c in classes {
        let Some(e) = by_id.get(c.entry_id.as_str()) else { continue };
        if c.category.is_none() {
            uncategorized += 1;
        }
        let mut extra = c.tags.clone();
        extra.retain(|t| Some(t) != c.category.as_ref());
        if let Some(t) = &c.category {
            *counts.entry(t.clone()).or_default() += 1;
        }
        if c.favorite {
            *counts.entry("Favorite".into()).or_default() += 1;
        }
        devices.push(DeviceTags {
            entry_id: c.entry_id.clone(),
            name: c.display_name.clone(),
            maker: c.manufacturer.clone(),
            formats: e.nfo.get("formats").cloned().unwrap_or_default(),
            kind: c.kind,
            category_tag: c.category.clone(),
            favorite: c.favorite,
            hidden: c.hidden,
            extra_tags: extra,
        });
    }
    devices.sort_by(|a, b| a.category_tag.cmp(&b.category_tag).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let mut tag_counts: Vec<_> = counts.into_iter().collect();
    tag_counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    TagPreview { devices, tag_counts, uncategorized }
}

#[cfg(test)]
mod tests;
