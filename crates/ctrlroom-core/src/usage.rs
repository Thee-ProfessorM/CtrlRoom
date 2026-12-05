//! Which plugins you use, read from your FL Studio project files (.flp). Read only.
//!
//! A project file stores each plugin it loads with the same events as a preset: event 201
//! holds FL Studio's own plugin name (like "Fruity Limiter"), and the wrapper data holds
//! field 0x36 (plugin name, like "FabFilter Pro-Q 4") and 0x37 (plugin file path).
//! A plugin counts as used on the date the project file was last saved.

use crate::model::{Classification, Entry};
use crate::util::normalize_name;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Largest project file CtrlRoom reads.
const MAX_FLP: u64 = 400 * 1024 * 1024;
const MAX_PROJECTS: usize = 50_000;

/// Plugin names found in one project.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ProjectPlugins {
    /// Normalized plugin names (from the wrapper and FL's own names).
    pub names: HashSet<String>,
    /// Normalized plugin file names without extension, from paths.
    pub files: HashSet<String>,
}

/// Read plugin names from a project file's bytes. Unknown data is skipped.
pub fn read_flp(b: &[u8]) -> ProjectPlugins {
    let mut out = ProjectPlugins::default();
    if b.len() < 16 || &b[0..4] != b"FLhd" {
        return out;
    }
    let mut i = 0;
    while i + 2 < b.len() {
        // Event 201: FL Studio's plugin name, UTF-16 with a one byte length.
        if b[i] == 201 {
            let len = b[i + 1] as usize;
            if (4..128).contains(&len) && len % 2 == 0 && i + 2 + len <= b.len() {
                let data = &b[i + 2..i + 2 + len];
                let printable = data.chunks_exact(2).take_while(|c| c != &[0, 0]).all(|c| c[1] == 0 && (0x20..0x7f).contains(&c[0]));
                if data.ends_with(&[0, 0]) && printable {
                    if let Some(t) = crate::fst::utf16(data) {
                        if !t.eq_ignore_ascii_case("Fruity Wrapper") {
                            add(&mut out.names, &t);
                        }
                        i += 2 + len;
                        continue;
                    }
                }
            }
        }
        // Wrapper fields: u32 id, u64 length, UTF-8 text.
        if i + 12 <= b.len() && b[i + 1] == 0 && b[i + 2] == 0 && b[i + 3] == 0 && (0x36..=0x37).contains(&b[i]) {
            let len = u64::from_le_bytes(b[i + 4..i + 12].try_into().unwrap()) as usize;
            if len > 0 && len <= 2048 && i + 12 + len <= b.len() {
                if let Some(t) = crate::fst::clean_text(&b[i + 12..i + 12 + len]) {
                    if b[i] == 0x36 {
                        add(&mut out.names, &t);
                    } else {
                        add(&mut out.files, &file_stem(&t));
                    }
                    i += 12 + len;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

fn add(set: &mut HashSet<String>, s: &str) {
    let n = normalize_name(s);
    if !n.is_empty() {
        set.insert(n);
    }
}

/// "C:\...\FabFilter Pro-Q 4.vst3\Contents\x86_64-win\FabFilter Pro-Q 4.vst3" -> "FabFilter Pro-Q 4".
fn file_stem(path: &str) -> String {
    let last = path.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(path);
    let l = last.to_lowercase();
    for ext in [".vst3", ".dll", ".clap", ".vst", ".component"] {
        if l.ends_with(ext) {
            return last[..last.len() - ext.len()].to_string();
        }
    }
    last.to_string()
}

/// When one plugin entry was last used.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Use {
    /// Save date of the newest project that uses it (RFC 3339).
    pub last_used: Option<String>,
    pub projects: u32,
    pub last_project: Option<String>,
}

/// Result of reading the project folders. Stored by plugin name, not by entry, so it stays
/// right after CtrlRoom moves or renames entries.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageReport {
    pub scanned_at: String,
    pub folders: Vec<String>,
    pub projects: usize,
    pub unreadable: usize,
    pub by_name: BTreeMap<String, Use>,
    pub by_file: BTreeMap<String, Use>,
}

/// Names an entry can appear under in a project.
fn entry_keys(e: &Entry, c: &Classification) -> (Vec<String>, Vec<String>) {
    let mut names = Vec::new();
    let mut files = Vec::new();
    let push = |v: &mut Vec<String>, s: &str| {
        let n = normalize_name(s);
        if !n.is_empty() && !v.contains(&n) {
            v.push(n);
        }
    };
    if let Some(f) = &e.fst {
        if let Some(p) = &f.plugin_name {
            push(&mut names, p);
        }
        if let Some(p) = &f.path {
            push(&mut files, &file_stem(p));
        }
        if f.is_native() {
            if let Some(n) = f.internal.as_deref().or(f.display.as_deref()) {
                push(&mut names, n);
            }
        }
    }
    if names.is_empty() && files.is_empty() {
        push(&mut names, &c.display_name);
    }
    (names, files)
}

/// When an entry was last used, from a stored report.
pub fn use_for(r: &UsageReport, e: &Entry, c: &Classification) -> Option<Use> {
    let (names, files) = entry_keys(e, c);
    let mut best: Option<Use> = None;
    for u in names.iter().filter_map(|n| r.by_name.get(n)).chain(files.iter().filter_map(|f| r.by_file.get(f))) {
        best = Some(match best {
            Some(b) if b.last_used >= u.last_used => Use { projects: b.projects.max(u.projects), ..b },
            Some(b) => Use { projects: b.projects.max(u.projects), ..u.clone() },
            None => u.clone(),
        });
    }
    best
}

/// All .flp files under the folders, newest first. Skips folders it cannot read.
pub fn find_projects(folders: &[PathBuf]) -> Vec<(PathBuf, SystemTime)> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = folders.to_vec();
    let mut seen = HashSet::new();
    while let Some(d) = stack.pop() {
        if out.len() >= MAX_PROJECTS || !seen.insert(d.clone()) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for ent in rd.flatten() {
            let Ok(ft) = ent.file_type() else { continue };
            let p = ent.path();
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("flp")) {
                if let Ok(m) = ent.metadata() {
                    if m.len() <= MAX_FLP {
                        out.push((p, m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out
}

/// Read every project and record, per plugin name, when it was last used.
pub fn build_report(folders: &[PathBuf]) -> UsageReport {
    let projects = find_projects(folders);
    let mut r = UsageReport {
        scanned_at: crate::util::now_iso(),
        folders: folders.iter().map(|f| f.to_string_lossy().to_string()).collect(),
        projects: projects.len(),
        ..Default::default()
    };
    for (path, mtime) in &projects {
        let Ok(bytes) = std::fs::read(path) else {
            r.unreadable += 1;
            continue;
        };
        let found = read_flp(&bytes);
        let when = chrono::DateTime::<chrono::Utc>::from(*mtime).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string());
        for (map, keys) in [(&mut r.by_name, &found.names), (&mut r.by_file, &found.files)] {
            for k in keys {
                let u = map.entry(k.clone()).or_default();
                u.projects += 1;
                // Projects come newest first, so the first one seen is the last use.
                if u.last_used.is_none() {
                    u.last_used = Some(when.clone());
                    u.last_project = name.clone();
                }
            }
        }
    }
    r
}

/// A tiny project-like file holding one wrapped plugin and one FL Studio plugin.
/// Used for synthetic data and tests.
pub fn build_flp(wrapped: &str, path: &str, native: &str) -> Vec<u8> {
    let mut b = b"FLhd".to_vec();
    b.extend(6u32.to_le_bytes());
    b.extend([0, 0, 1, 0, 96, 0]);
    b.extend(b"FLdt");
    b.extend(0u32.to_le_bytes());
    let mut w = Vec::new();
    for (id, s) in [(0x36u32, wrapped), (0x37, path)] {
        w.extend(id.to_le_bytes());
        w.extend((s.len() as u64).to_le_bytes());
        w.extend(s.as_bytes());
    }
    b.push(212);
    b.push(w.len() as u8);
    b.extend(w);
    let u: Vec<u8> = native.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect();
    b.push(201);
    b.push(u.len() as u8);
    b.extend(u);
    b
}

/// FL Studio's usual project folder, next to the Plugin database:
/// `...\FL Studio\Presets\Plugin database` -> `...\FL Studio\Projects`.
pub fn default_project_dir(db: &Path) -> Option<PathBuf> {
    let fl = db.parent()?.parent()?;
    let p = fl.join("Projects");
    p.is_dir().then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_project_plugins() {
        let f = read_flp(&build_flp("FabFilter Pro-Q 4", r"C:\VST3\FabFilter\FabFilter Pro-Q 4.vst3", "Fruity Limiter"));
        assert!(f.names.contains(&normalize_name("FabFilter Pro-Q 4")));
        assert!(f.names.contains(&normalize_name("Fruity Limiter")));
        assert!(f.files.contains(&normalize_name("FabFilter Pro-Q 4")));
        assert!(read_flp(b"not a project").names.is_empty());
        assert_eq!(file_stem(r"C:\a\X.vst3\Contents\x86_64-win\X.vst3"), "X");
        assert_eq!(file_stem("/x/y/Serum_x64.dll"), "Serum_x64");
        assert_eq!(file_stem("/Library/Audio/Plug-Ins/Components/Serum.component"), "Serum");
    }
}
