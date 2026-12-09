//! Pro Tools support. Read only.
//!
//! Pro Tools has no user folders in its plugin menus. It sorts the menu by category or by
//! maker, using data compiled into each plugin, and that cannot be changed from outside.
//! So for Pro Tools CtrlRoom is a browser: it lists the AAX plugins, sorts them with the
//! same rules and corrections as the FL Studio version, and never changes a file.
//!
//! What we read (never write, never run):
//! - `<Plug-Ins>/**/<name>.aaxplugin` bundle folders. Pro Tools scans sub folders too.
//! - `Contents/Info.plist` when there is one (mostly on Mac): name, bundle id, version.
//! - On Windows, the version block inside `Contents/x64/<name>.aaxplugin` for the maker
//!   name. That is plain reading of bytes, the plugin is never loaded.
//! - The sibling `Plug-Ins (Unused)` folder, where Pro Tools keeps plugins that are off.
//!
//! Each plugin becomes an [`Entry`] with an id like `pt:effect:pro-q 4` and no files, so
//! the planner has nothing to move. The engine also refuses to apply for Pro Tools.

pub mod aax;

use crate::classify::{self, Rules};
use crate::model::*;
use crate::util::{normalize_name, now_iso};
use anyhow::{bail, Result};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub use aax::AaxBundle;

/// Name of the folder Pro Tools uses for plugins that are turned off.
pub const UNUSED_FOLDER: &str = "Plug-Ins (Unused)";

/// Where Pro Tools keeps AAX plugins on this kind of computer.
pub fn default_plugin_folders() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if cfg!(windows) {
        let common = std::env::var_os("CommonProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files\Common Files"));
        out.push(common.join("Avid").join("Audio").join("Plug-Ins"));
    } else if cfg!(target_os = "macos") {
        out.push(PathBuf::from("/Library/Application Support/Avid/Audio/Plug-Ins"));
    }
    out
}

/// A Pro Tools plugin folder CtrlRoom found or was given.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PtCandidate {
    pub path: String,
    pub exists: bool,
    pub plugin_count: usize,
    pub unused_count: usize,
}

pub fn describe(path: &Path) -> PtCandidate {
    let exists = path.is_dir();
    PtCandidate {
        path: path.to_string_lossy().into_owned(),
        exists,
        plugin_count: if exists { aax::find_bundles(path).len() } else { 0 },
        unused_count: unused_folder(path).map(|u| aax::find_bundles(&u).len()).unwrap_or(0),
    }
}

pub fn candidates() -> Vec<PtCandidate> {
    default_plugin_folders().iter().map(|p| describe(p)).collect()
}

/// The `Plug-Ins (Unused)` folder next to `plugins`, if it exists.
pub fn unused_folder(plugins: &Path) -> Option<PathBuf> {
    let u = plugins.parent()?.join(UNUSED_FOLDER);
    u.is_dir().then_some(u)
}

/// Accept the Plug-Ins folder itself, or its parent `Audio` folder.
pub fn resolve_user_choice(path: &Path) -> Option<PathBuf> {
    if path.file_name().is_some_and(|n| n == UNUSED_FOLDER) {
        return path.parent().map(|p| p.join("Plug-Ins")).filter(|p| p.is_dir());
    }
    for inner in [path.join("Plug-Ins"), path.join("Audio").join("Plug-Ins")] {
        if inner.is_dir() {
            return Some(inner);
        }
    }
    (!aax::find_bundles(path).is_empty() || path.file_name().is_some_and(|n| n == "Plug-Ins")).then(|| path.to_path_buf())
}

/// Decide effect or instrument. AAX bundles do not say so without loading them, so this
/// uses CtrlRoom's plugin library and name keywords. Default is effect.
pub fn guess_kind(rules: &Rules, names: &[String]) -> (Kind, Option<String>) {
    if let Some((k, why)) = classify::guess_kind(rules, names) {
        return (k, Some(why));
    }
    (Kind::Effect, None)
}

/// Read-only scan of a Pro Tools plugin folder (and its `Plug-Ins (Unused)` sibling).
pub fn scan(root: &Path, rules: &Rules) -> Result<Inventory> {
    if !root.is_dir() {
        bail!("Can't find the Pro Tools plugin folder at {}.", root.display());
    }
    let mut problems = Vec::new();
    let mut bundles: Vec<(AaxBundle, bool)> = aax::find_bundles(root).into_iter().map(|p| (aax::read_bundle(&p, root), true)).collect();
    if let Some(u) = unused_folder(root) {
        bundles.extend(aax::find_bundles(&u).into_iter().map(|p| (aax::read_bundle(&p, &u), false)));
    }
    bundles.sort_by(|a, b| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()).then(b.1.cmp(&a.1)));

    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut entries = Vec::new();
    for (b, enabled) in bundles {
        if b.is_shell() {
            problems.push(Problem {
                path: b.path.clone(),
                message: format!("\"{}\" holds many plugins in one file. Pro Tools lists each one, CtrlRoom shows the shell only.", b.name),
                blocking: false,
            });
        }
        let names: Vec<String> = [Some(b.name.clone()), b.product.clone()].into_iter().flatten().collect();
        let (kind, _why) = guess_kind(rules, &names);
        let base = format!("pt:{}:{}", kind.key(), normalize_name(&b.name));
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        let id = if *n == 1 { base } else { format!("{base}#{n}") };
        let mut nfo = BTreeMap::new();
        nfo.insert("name".to_string(), b.name.clone());
        if let Some(v) = &b.vendor {
            nfo.insert("vendor".into(), v.clone());
        }
        if let Some(v) = &b.version {
            nfo.insert("version".into(), v.clone());
        }
        if let Some(v) = &b.bundle_id {
            nfo.insert("bundle_id".into(), v.clone());
        }
        nfo.insert("path".into(), b.path.clone());
        nfo.insert("enabled".into(), if enabled { "yes" } else { "no" }.into());
        nfo.insert("format".into(), "AAX".into());
        // Sub folders the user made inside Plug-Ins count as their own sorting.
        let mut rel_dir = kind.folder().to_string();
        if let Some(sub) = &b.subfolder {
            rel_dir.push('/');
            rel_dir.push_str(sub);
        }
        let fst = Some(crate::fst::FstInfo { plugin_name: Some(b.name.clone()), vendor: b.vendor.clone(), format: Some("AAX".into()), ..Default::default() });
        entries.push(Entry {
            id,
            kind,
            stem: b.name.clone(),
            rel_dir,
            files: Vec::new(),
            has_preset: false,
            thumbnail: None,
            nfo,
            unknown_extensions: Vec::new(),
            total_size: 0,
            fst,
        });
    }
    Ok(Inventory {
        root: root.to_string_lossy().into_owned(),
        entries,
        installed: Vec::new(),
        loose_files: Vec::new(),
        problems,
        installed_fingerprint: String::new(),
        installed_file_count: 0,
        scanned_at: now_iso(),
    })
}

#[cfg(test)]
mod tests;
