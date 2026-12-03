//! Phase D: complete, verified, timestamped backups of the whole Plugin database.

use crate::env::{AppPaths, Host};
use crate::model::FileRecord;
use crate::util::{self, rel_to_string, sha256_file};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "manifest.json";
pub const DATA_DIR: &str = "Plugin database";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub id: String,
    pub created_at: String,
    pub source_root: String,
    pub reason: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub verified: bool,
    pub transaction_id: Option<String>,
    pub files: Vec<FileRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSummary {
    pub id: String,
    pub created_at: String,
    pub source_root: String,
    pub reason: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub verified: bool,
    pub transaction_id: Option<String>,
    pub location: String,
}

/// Testing switches. Leave at default in real use.
#[derive(Debug, Clone, Default)]
pub struct BackupFaults {
    /// Corrupt one copied file so verification fails.
    pub corrupt_copy: bool,
}

pub fn backup_dir(paths: &AppPaths, id: &str) -> PathBuf {
    paths.backups_dir.join(id)
}

/// Every regular file under `root`, with hashes. Refuses links.
pub fn list_files(root: &Path) -> Result<Vec<FileRecord>> {
    let mut out = Vec::new();
    if !root.exists() {
        return Ok(out);
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for item in fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
            let item = item?;
            let p = item.path();
            let meta = fs::symlink_metadata(&p)?;
            if crate::inventory::link_kind(&meta).is_some() {
                bail!("{} is a link or junction. CtrlRoom will not follow it.", p.display());
            }
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file() {
                out.push(FileRecord {
                    rel_path: rel_to_string(p.strip_prefix(root)?),
                    size: meta.len(),
                    sha256: sha256_file(&p)?,
                    readonly: meta.permissions().readonly(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(out)
}

/// Every empty folder under `root` (so restores bring them back too).
pub fn list_empty_dirs(root: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    if !root.exists() {
        return Ok(out);
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut any = false;
        for item in fs::read_dir(&dir)? {
            any = true;
            let p = item?.path();
            if fs::symlink_metadata(&p)?.is_dir() {
                stack.push(p);
            }
        }
        if !any && dir != root {
            out.push(rel_to_string(dir.strip_prefix(root)?));
        }
    }
    Ok(out)
}

pub fn create_backup(
    db_root: &Path,
    paths: &AppPaths,
    host: &dyn Host,
    reason: &str,
    transaction_id: Option<String>,
    faults: &BackupFaults,
) -> Result<BackupManifest> {
    paths.ensure()?;
    let files = list_files(db_root).context("listing the plugin database for backup")?;
    let empty_dirs = list_empty_dirs(db_root)?;
    let total: u64 = files.iter().map(|f| f.size).sum();
    if let Some(free) = host.free_space(&paths.backups_dir) {
        let need = total + total / 20 + 1024 * 1024;
        if free < need {
            bail!(
                "Not enough disk space for a backup. Needed about {} MB, free {} MB on the backup drive.",
                need / 1_048_576 + 1,
                free / 1_048_576
            );
        }
    }
    let id = format!("{}_{}", util::stamp(), &uuid::Uuid::new_v4().simple().to_string()[..6]);
    let dir = backup_dir(paths, &id);
    let data = dir.join(DATA_DIR);
    fs::create_dir_all(&data)?;
    let result = (|| -> Result<BackupManifest> {
        for f in &files {
            let src = util::safe_join(db_root, &f.rel_path)?;
            let dst = util::safe_join(&data, &f.rel_path)?;
            util::copy_file(&src, &dst)?;
        }
        for d in &empty_dirs {
            fs::create_dir_all(util::safe_join(&data, d)?)?;
        }
        if faults.corrupt_copy {
            if let Some(f) = files.first() {
                let p = util::safe_join(&data, &f.rel_path)?;
                let mut perms = fs::metadata(&p)?.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                fs::set_permissions(&p, perms)?;
                fs::write(&p, b"corrupted by test")?;
            }
        }
        // Verify: every file present with the same bytes.
        let copied = list_files(&data)?;
        if copied.len() != files.len() {
            bail!("Backup check failed: expected {} files, found {}.", files.len(), copied.len());
        }
        for (a, b) in files.iter().zip(copied.iter()) {
            if a.rel_path != b.rel_path || a.sha256 != b.sha256 {
                bail!("Backup check failed for {}. The copy does not match the original.", a.rel_path);
            }
        }
        let m = BackupManifest {
            id: id.clone(),
            created_at: util::now_iso(),
            source_root: db_root.to_string_lossy().into_owned(),
            reason: reason.to_string(),
            file_count: files.len(),
            total_bytes: total,
            verified: true,
            transaction_id: transaction_id.clone(),
            files: files.clone(),
        };
        let mut with_dirs = serde_json::to_value(&m)?;
        with_dirs["empty_dirs"] = serde_json::to_value(&empty_dirs)?;
        util::write_atomic(&dir.join(MANIFEST), serde_json::to_string_pretty(&with_dirs)?.as_bytes())?;
        Ok(m)
    })();
    if result.is_err() {
        // A failed backup is useless and misleading. Remove it.
        let _ = util::remove_dir_all_force(&dir);
    }
    result
}

pub fn read_manifest(paths: &AppPaths, id: &str) -> Result<BackupManifest> {
    let p = backup_dir(paths, id).join(MANIFEST);
    let text = fs::read_to_string(&p).with_context(|| format!("read {}", p.display()))?;
    Ok(serde_json::from_str(&text)?)
}

pub fn read_empty_dirs(paths: &AppPaths, id: &str) -> Vec<String> {
    let p = backup_dir(paths, id).join(MANIFEST);
    fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| serde_json::from_value(v["empty_dirs"].clone()).ok())
        .unwrap_or_default()
}

pub fn list_backups(paths: &AppPaths) -> Result<Vec<BackupSummary>> {
    let mut out = Vec::new();
    if !paths.backups_dir.exists() {
        return Ok(out);
    }
    for item in fs::read_dir(&paths.backups_dir)? {
        let item = item?;
        if !item.path().join(MANIFEST).exists() {
            continue;
        }
        if let Ok(m) = read_manifest(paths, &item.file_name().to_string_lossy()) {
            out.push(BackupSummary {
                location: item.path().to_string_lossy().into_owned(),
                id: m.id,
                created_at: m.created_at,
                source_root: m.source_root,
                reason: m.reason,
                file_count: m.file_count,
                total_bytes: m.total_bytes,
                verified: m.verified,
                transaction_id: m.transaction_id,
            });
        }
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(out)
}

/// Re-check an existing backup against its manifest.
pub fn verify_backup(paths: &AppPaths, id: &str) -> Result<bool> {
    let m = read_manifest(paths, id)?;
    let files = list_files(&backup_dir(paths, id).join(DATA_DIR))?;
    Ok(files.len() == m.files.len() && files.iter().zip(m.files.iter()).all(|(a, b)| a.rel_path == b.rel_path && a.sha256 == b.sha256))
}

/// Only ever called when the user asks to delete a backup.
pub fn delete_backup(paths: &AppPaths, id: &str) -> Result<()> {
    if id.contains('/') || id.contains('\\') || id.contains("..") || id.is_empty() {
        bail!("Invalid backup id");
    }
    util::remove_dir_all_force(&backup_dir(paths, id))
}
