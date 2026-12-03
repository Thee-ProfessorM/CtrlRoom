//! Phase A: read the Plugin database without changing anything.

use crate::model::*;
use crate::nfo;
use crate::util::{self, rel_to_string, sha256_file};
use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

/// Extensions FL Studio uses for plugin database entries.
pub const PRESET_EXT: &str = "fst";
pub const INFO_EXT: &str = "nfo";
pub const IMAGE_EXTS: [&str; 5] = ["png", "bmp", "jpg", "jpeg", "gif"];

/// Files that sit next to entries but are not entries.
const SYSTEM_FILES: [&str; 3] = ["desktop.ini", "thumbs.db", ".ds_store"];

/// What kind of link or special file a path is, if any.
pub fn link_kind(meta: &fs::Metadata) -> Option<&'static str> {
    if meta.file_type().is_symlink() {
        return Some("symbolic link or junction");
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE: u32 = 0x400;
        if meta.file_attributes() & REPARSE != 0 && meta.is_dir() {
            return Some("folder junction or reparse point");
        }
    }
    None
}

/// True for cloud placeholder files (for example OneDrive "online-only" files).
pub fn is_cloud_placeholder(_meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_OPEN: u32 = 0x40000;
        const RECALL_ON_DATA: u32 = 0x400000;
        return _meta.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA) != 0;
    }
    #[allow(unreachable_code)]
    false
}

pub fn split_name(file_name: &str) -> (String, String) {
    match file_name.rfind('.') {
        Some(i) if i > 0 => (file_name[..i].to_string(), file_name[i + 1..].to_lowercase()),
        _ => (file_name.to_string(), String::new()),
    }
}

struct RawFile {
    name: String,
    record: FileRecord,
}

/// Read one folder level: files and sub folders. Links are reported, never followed.
fn read_dir_level(
    root: &Path,
    dir: &Path,
    problems: &mut Vec<Problem>,
    hash: bool,
) -> Result<(Vec<RawFile>, Vec<std::path::PathBuf>)> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    let rd = fs::read_dir(dir).with_context(|| format!("read folder {}", dir.display()))?;
    let mut items: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    items.sort_by_key(|e| e.file_name());
    for item in items {
        let path = item.path();
        let rel = rel_to_string(path.strip_prefix(root).unwrap_or(&path));
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                problems.push(Problem { path: rel, message: format!("Cannot read: {e}"), blocking: true });
                continue;
            }
        };
        if let Some(kind) = link_kind(&meta) {
            problems.push(Problem {
                path: rel,
                message: format!("This is a {kind}. CtrlRoom will not reorganize folders that contain links, to avoid touching files outside the database."),
                blocking: true,
            });
            continue;
        }
        if meta.is_dir() {
            dirs.push(path);
        } else if meta.is_file() {
            if is_cloud_placeholder(&meta) {
                problems.push(Problem {
                    path: rel.clone(),
                    message: "This file is stored online only (OneDrive or similar). It will be downloaded when CtrlRoom copies it.".into(),
                    blocking: false,
                });
            }
            let sha = if hash {
                match sha256_file(&path) {
                    Ok(h) => h,
                    Err(e) => {
                        problems.push(Problem {
                            path: rel,
                            message: format!("Cannot read this file (it may be locked by another program): {e:#}"),
                            blocking: true,
                        });
                        continue;
                    }
                }
            } else {
                String::new()
            };
            files.push(RawFile {
                name: item.file_name().to_string_lossy().into_owned(),
                record: FileRecord { rel_path: rel, size: meta.len(), sha256: sha, readonly: meta.permissions().readonly() },
            });
        } else {
            problems.push(Problem { path: rel, message: "Unsupported special file.".into(), blocking: true });
        }
    }
    Ok((files, dirs))
}

fn walk_kind(root: &Path, kind: Kind, entries: &mut Vec<Entry>, loose: &mut Vec<LooseFile>, problems: &mut Vec<Problem>) -> Result<()> {
    let top = root.join(kind.folder());
    if !top.exists() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(&top)?;
    if let Some(k) = link_kind(&meta) {
        problems.push(Problem {
            path: kind.folder().into(),
            message: format!("The {} folder is a {k}. CtrlRoom cannot safely replace it.", kind.folder()),
            blocking: true,
        });
        return Ok(());
    }
    let mut stack = vec![top];
    while let Some(dir) = stack.pop() {
        let (files, dirs) = read_dir_level(root, &dir, problems, true)?;
        stack.extend(dirs.into_iter().rev());
        let rel_dir = rel_to_string(dir.strip_prefix(root).unwrap_or(&dir));
        // Group files that share a base name (case-insensitive, like Windows).
        let mut groups: BTreeMap<String, (String, Vec<(String, FileRecord)>)> = BTreeMap::new();
        for f in files {
            if SYSTEM_FILES.contains(&f.name.to_lowercase().as_str()) {
                loose.push(LooseFile { file: f.record, reason: "Windows system file, kept in place".into() });
                continue;
            }
            let (stem, ext) = split_name(&f.name);
            groups
                .entry(stem.to_lowercase())
                .or_insert_with(|| (stem.clone(), Vec::new()))
                .1
                .push((ext, f.record));
        }
        for (_, (stem, files)) in groups {
            let has_preset = files.iter().any(|(e, _)| e == PRESET_EXT);
            let has_info = files.iter().any(|(e, _)| e == INFO_EXT);
            if !has_preset && !has_info {
                for (_, rec) in files {
                    loose.push(LooseFile { file: rec, reason: "Not a plugin entry, kept in place".into() });
                }
                continue;
            }
            let mut nfo_map = BTreeMap::new();
            let mut thumbnail = None;
            let mut unknown = Vec::new();
            let mut display_stem = stem.clone();
            let mut fst_info = None;
            for (ext, rec) in &files {
                if ext == INFO_EXT {
                    if let Ok(bytes) = fs::read(util::safe_join(root, &rec.rel_path)?) {
                        nfo_map = nfo::parse(&bytes);
                    }
                } else if ext == PRESET_EXT {
                    // The preset file's own spelling is the name FL Studio shows.
                    display_stem = split_name(rec.rel_path.rsplit('/').next().unwrap_or("")).0;
                    if let Ok(bytes) = fs::read(util::safe_join(root, &rec.rel_path)?) {
                        fst_info = Some(crate::fst::parse(&bytes)).filter(|i| !i.is_empty());
                    }
                } else if IMAGE_EXTS.contains(&ext.as_str()) {
                    if thumbnail.is_none() || ext == "png" {
                        thumbnail = Some(rec.rel_path.clone());
                    }
                } else {
                    unknown.push(if ext.is_empty() { "(none)".into() } else { ext.clone() });
                }
            }
            let total_size = files.iter().map(|(_, r)| r.size).sum();
            entries.push(Entry {
                id: String::new(),
                kind,
                stem: display_stem,
                rel_dir: rel_dir.clone(),
                files: files.into_iter().map(|(_, r)| r).collect(),
                has_preset,
                thumbnail,
                nfo: nfo_map,
                unknown_extensions: unknown,
                total_size,
                fst: fst_info,
            });
        }
    }
    Ok(())
}

/// Give every entry a stable id. Entries are keyed by kind and file name so that moving
/// an entry between folders keeps its id (and the user's corrections).
fn assign_ids(entries: &mut [Entry]) {
    entries.sort_by(|a, b| (a.kind, a.stem.to_lowercase(), &a.rel_dir).cmp(&(b.kind, b.stem.to_lowercase(), &b.rel_dir)));
    let mut seen: HashMap<String, usize> = HashMap::new();
    for e in entries.iter_mut() {
        let base = format!("{}:{}", e.kind.key(), e.stem.to_lowercase());
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        e.id = if *n == 1 { base } else { format!("{base}#{n}") };
    }
}

fn format_from_path(parts: &[&str]) -> Option<String> {
    // Installed/<Effects|Generators>/<Format>/...
    let f = parts.get(2)?;
    let known = ["VST", "VST3", "CLAP", "AU", "Fruity", "DX", "DirectX", "ReWire", "Native", "New"];
    known
        .iter()
        .find(|k| k.eq_ignore_ascii_case(f))
        .map(|k| k.to_string())
        .or_else(|| if parts.len() > 3 { Some(f.to_string()) } else { None })
}

fn walk_installed(root: &Path, problems: &mut Vec<Problem>) -> Result<(Vec<InstalledPlugin>, String, usize)> {
    let top = root.join("Installed");
    let mut plugins = Vec::new();
    let mut fingerprint_lines = Vec::new();
    if !top.exists() {
        return Ok((plugins, util::sha256_str(""), 0));
    }
    let mut stack = vec![top];
    let mut ignored = Vec::new();
    while let Some(dir) = stack.pop() {
        let (files, dirs) = read_dir_level(root, &dir, &mut ignored, true)?;
        stack.extend(dirs);
        for f in files {
            fingerprint_lines.push(format!("{}|{}|{}", f.record.rel_path.to_lowercase(), f.record.size, f.record.sha256));
            let (stem, ext) = split_name(&f.name);
            if ext != INFO_EXT || f.name.eq_ignore_ascii_case("VerifiedIDs.nfo") {
                continue;
            }
            let parts: Vec<&str> = f.record.rel_path.split('/').collect();
            // FL keeps a "New" folder that repeats recently found plugins.
            if parts.get(2).is_some_and(|p| p.eq_ignore_ascii_case("New")) {
                continue;
            }
            let bytes = fs::read(util::safe_join(root, &f.record.rel_path)?).unwrap_or_default();
            let map = nfo::parse(&bytes);
            let kind = match parts.get(1).map(|s| s.to_lowercase()) {
                Some(s) if s == "effects" => Some(Kind::Effect),
                Some(s) if s == "generators" => Some(Kind::Generator),
                _ => None,
            };
            plugins.push(InstalledPlugin {
                name: nfo::name(&map).map(str::to_string).unwrap_or(stem),
                vendor: nfo::vendor(&map).map(str::to_string),
                kind,
                format: format_from_path(&parts),
                rel_path: f.record.rel_path.clone(),
                nfo: map,
            });
        }
    }
    // Links inside Installed are only reported; CtrlRoom never changes Installed.
    for p in ignored {
        problems.push(Problem { path: p.path, message: format!("(Installed, read only) {}", p.message), blocking: false });
    }
    fingerprint_lines.sort();
    let count = fingerprint_lines.len();
    Ok((plugins, util::sha256_str(&fingerprint_lines.join("\n")), count))
}

/// Fingerprint of the Installed folder only, used before and after an apply.
pub fn installed_fingerprint(root: &Path) -> Result<String> {
    let mut p = Vec::new();
    Ok(walk_installed(root, &mut p)?.1)
}

/// Phase A. Reads the database at `root`. Never writes anything.
pub fn scan(root: &Path) -> Result<Inventory> {
    if !root.is_dir() {
        anyhow::bail!("The folder {} does not exist", root.display());
    }
    let mut entries = Vec::new();
    let mut loose = Vec::new();
    let mut problems = Vec::new();
    for kind in Kind::all() {
        walk_kind(root, kind, &mut entries, &mut loose, &mut problems)?;
    }
    assign_ids(&mut entries);
    for e in &entries {
        if !e.unknown_extensions.is_empty() {
            problems.push(Problem {
                path: format!("{}/{}", e.rel_dir, e.stem),
                message: format!("Unknown file type(s) {} kept together with this entry.", e.unknown_extensions.join(", ")),
                blocking: false,
            });
        }
    }
    let (installed, fp, count) = walk_installed(root, &mut problems)?;
    Ok(Inventory {
        root: root.to_string_lossy().into_owned(),
        entries,
        installed,
        loose_files: loose,
        problems,
        installed_fingerprint: fp,
        installed_file_count: count,
        scanned_at: util::now_iso(),
    })
}

/// Every file under Effects and Generators (entries and loose files), for checks.
pub fn all_tree_files(inv: &Inventory) -> Vec<&FileRecord> {
    inv.entries.iter().flat_map(|e| e.files.iter()).chain(inv.loose_files.iter().map(|l| &l.file)).collect()
}
