//! Phases E to H: staging, commit, validation and recovery.
//!
//! Replacing two folder trees can never be truly atomic, so CtrlRoom does it in small
//! steps and writes a journal to disk before and after each one. If anything fails, or
//! the computer crashes, the journal says exactly how to put the original folders back.
//!
//! Layout during a transaction (all on the same drive as the database, so moves are
//! instant renames):
//!
//! ```text
//! Presets/
//!   Plugin database/              <- the live database
//!   .ctrlroom-staging-<id>/       <- new Effects and Generators trees are built here
//!   .ctrlroom-previous-<id>/      <- the original trees are parked here during the swap
//! ```

use crate::backup::{self, BackupFaults, BackupManifest};
use crate::env::{AppPaths, Host};
use crate::inventory;
use crate::model::*;
use crate::plan::{ItemStatus, Plan};
use crate::util::{self, safe_join};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const TREES: [&str; 2] = ["Effects", "Generators"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TxnState {
    Started,
    BackupVerified,
    Staged,
    Committing,
    Committed,
    Done,
    RolledBack,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Journal {
    pub id: String,
    pub action: String,
    pub created_at: String,
    pub db_root: String,
    pub staging_dir: String,
    pub previous_dir: String,
    pub backup_id: Option<String>,
    /// Whether each tree existed before (so rollback knows what "original" means).
    pub had_original: BTreeMap<String, bool>,
    pub state: TxnState,
    pub log: Vec<String>,
    pub error: Option<String>,
    pub expected_files: usize,
    pub installed_fingerprint: String,
    /// Entry id changes caused by renames (old id -> new id), so saved corrections follow.
    #[serde(default)]
    pub renamed_ids: BTreeMap<String, String>,
}

impl Journal {
    fn path(paths: &AppPaths, id: &str) -> PathBuf {
        paths.journals().join(format!("{id}.json"))
    }
    pub fn save(&self, paths: &AppPaths) -> Result<()> {
        util::write_atomic(&Journal::path(paths, &self.id), serde_json::to_string_pretty(self)?.as_bytes())
    }
    fn step(&mut self, paths: &AppPaths, state: Option<TxnState>, msg: impl Into<String>) -> Result<()> {
        if let Some(s) = state {
            self.state = s;
        }
        self.log.push(format!("{} {}", util::now_iso(), msg.into()));
        self.save(paths)
    }
    pub fn load(paths: &AppPaths, id: &str) -> Result<Journal> {
        Ok(serde_json::from_str(&fs::read_to_string(Journal::path(paths, id))?)?)
    }
}

/// Where a step can be made to fail on purpose in tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultPoint {
    /// After N files were copied into staging.
    StagingCopy(usize),
    /// After the original tree with this index (0 = Effects, 1 = Generators) was parked.
    AfterParkOriginal(usize),
    /// After the new tree with this index was moved into place.
    AfterPlaceNew(usize),
    /// During final validation.
    Validation,
}

#[derive(Debug, Clone, Default)]
pub struct Faults {
    pub backup: BackupFaults,
    /// Fail with an error at this point (rollback runs).
    pub fail_at: Option<FaultPoint>,
    /// Stop dead at this point, like a power cut (no rollback runs; use `recover`).
    pub crash_at: Option<FaultPoint>,
}

impl Faults {
    fn hit(&self, p: FaultPoint) -> Result<()> {
        if self.crash_at == Some(p) {
            return Err(anyhow!(Crash));
        }
        if self.fail_at == Some(p) {
            bail!("Simulated failure at {p:?}");
        }
        Ok(())
    }
}

/// Marker error for simulated crashes in tests.
#[derive(Debug)]
pub struct Crash;
impl std::fmt::Display for Crash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "simulated crash")
    }
}
impl std::error::Error for Crash {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxnReport {
    pub id: String,
    pub action: String,
    pub backup_id: Option<String>,
    pub files_written: usize,
    pub entries_moved: usize,
    pub validated: bool,
    pub log: Vec<String>,
    pub renamed_ids: BTreeMap<String, String>,
}

/// One file that must exist in the new trees, with the bytes it must have.
#[derive(Debug, Clone)]
pub struct Expected {
    pub source: PathBuf,
    /// Path relative to the database root, e.g. `Effects/01 - EQ/Pro-Q 4.fst`.
    pub dest_rel: String,
    pub sha256: String,
}

fn work_dirs(db_root: &Path, id: &str) -> Result<(PathBuf, PathBuf)> {
    let parent = db_root.parent().ok_or_else(|| anyhow!("The plugin database folder has no parent folder"))?;
    Ok((parent.join(format!(".ctrlroom-staging-{id}")), parent.join(format!(".ctrlroom-previous-{id}"))))
}

/// Checks that must pass before anything is written.
pub fn preflight(db_root: &Path, host: &dyn Host, bytes_to_stage: u64) -> Result<()> {
    let running = host.running_fl();
    if !running.is_empty() {
        bail!("FL Studio is running ({}). Please close FL Studio first, then try again.", running.join(", "));
    }
    if !db_root.is_dir() {
        bail!("The plugin database folder {} was not found.", db_root.display());
    }
    let meta = fs::symlink_metadata(db_root)?;
    if inventory::link_kind(&meta).is_some() {
        bail!("The plugin database folder is a link or junction. CtrlRoom will not change it.");
    }
    for t in TREES {
        let p = db_root.join(t);
        if p.exists() && inventory::link_kind(&fs::symlink_metadata(&p)?).is_some() {
            bail!("The {t} folder is a link or junction. CtrlRoom will not replace it.");
        }
    }
    if let Some(free) = host.free_space(db_root) {
        let need = bytes_to_stage + bytes_to_stage / 10 + 1024 * 1024;
        if free < need {
            bail!(
                "Not enough disk space next to the plugin database. Needed about {} MB, free {} MB.",
                need / 1_048_576 + 1,
                free / 1_048_576
            );
        }
    }
    Ok(())
}

/// Build the list of files the new trees must contain, from a plan.
pub fn expected_from_plan(db_root: &Path, inv: &Inventory, plan: &Plan) -> Result<Vec<Expected>> {
    let mut by_path: BTreeMap<&str, &FileRecord> = BTreeMap::new();
    for f in inventory::all_tree_files(inv) {
        by_path.insert(f.rel_path.as_str(), f);
    }
    let mut out = Vec::new();
    for item in &plan.items {
        if item.status == ItemStatus::Hide {
            continue;
        }
        for m in &item.files {
            let rec = by_path.get(m.from.as_str()).ok_or_else(|| anyhow!("Plan refers to unknown file {}", m.from))?;
            out.push(Expected { source: safe_join(db_root, &m.from)?, dest_rel: m.to.clone(), sha256: rec.sha256.clone() });
        }
    }
    for l in &inv.loose_files {
        out.push(Expected { source: safe_join(db_root, &l.file.rel_path)?, dest_rel: l.file.rel_path.clone(), sha256: l.file.sha256.clone() });
    }
    for e in &out {
        let top = e.dest_rel.split('/').next().unwrap_or("");
        if !TREES.contains(&top) {
            bail!("Refusing to write outside Effects and Generators: {}", e.dest_rel);
        }
    }
    Ok(out)
}

/// Hidden entries are copied into CtrlRoom's own folder so they stay recoverable.
fn store_hidden(db_root: &Path, paths: &AppPaths, txn_id: &str, plan: &Plan) -> Result<()> {
    for item in plan.items.iter().filter(|i| i.status == ItemStatus::Hide) {
        for m in &item.files {
            let dst = safe_join(&paths.hidden().join(txn_id), &m.from)?;
            if !dst.exists() {
                util::copy_file(&safe_join(db_root, &m.from)?, &dst)?;
            }
        }
    }
    Ok(())
}

/// Hook run after the backup and before staging.
pub type BeforeStaging<'a> = Box<dyn FnOnce(&str) -> Result<()> + 'a>;

pub struct TxnInput<'a> {
    pub action: &'a str,
    pub db_root: &'a Path,
    pub paths: &'a AppPaths,
    pub host: &'a dyn Host,
    pub faults: &'a Faults,
    pub expected: Vec<Expected>,
    pub empty_dirs: Vec<String>,
    pub installed_fingerprint: String,
    pub entries_moved: usize,
    pub renamed_ids: BTreeMap<String, String>,
    /// Called after the backup and before staging (used to store hidden entries).
    pub before_staging: Option<BeforeStaging<'a>>,
}

/// Run a full transaction: backup, stage, swap, validate, clean up.
pub fn run(input: TxnInput) -> Result<TxnReport> {
    let TxnInput { action, db_root, paths, host, faults, expected, empty_dirs, installed_fingerprint, entries_moved, renamed_ids, before_staging } = input;
    paths.ensure()?;
    let bytes: u64 = expected.iter().filter_map(|e| fs::metadata(&e.source).ok()).map(|m| m.len()).sum();
    preflight(db_root, host, bytes)?;

    let id = format!("{}_{}", util::stamp(), &uuid::Uuid::new_v4().simple().to_string()[..6]);
    let (staging, previous) = work_dirs(db_root, &id)?;
    let mut j = Journal {
        id: id.clone(),
        action: action.to_string(),
        created_at: util::now_iso(),
        db_root: db_root.to_string_lossy().into_owned(),
        staging_dir: staging.to_string_lossy().into_owned(),
        previous_dir: previous.to_string_lossy().into_owned(),
        backup_id: None,
        had_original: TREES.iter().map(|t| (t.to_string(), db_root.join(t).exists())).collect(),
        state: TxnState::Started,
        log: Vec::new(),
        error: None,
        expected_files: expected.len(),
        installed_fingerprint: installed_fingerprint.clone(),
        renamed_ids: renamed_ids.clone(),
    };
    j.step(paths, None, format!("Started {action}"))?;

    // Phase D: backup.
    let manifest: BackupManifest = match backup::create_backup(db_root, paths, host, &format!("Before {action}"), Some(id.clone()), &faults.backup) {
        Ok(m) => m,
        Err(e) => {
            j.error = Some(format!("{e:#}"));
            j.step(paths, Some(TxnState::Failed), "Backup failed. Nothing was changed.")?;
            return Err(e.context("Backup failed, so nothing was changed"));
        }
    };
    j.backup_id = Some(manifest.id.clone());
    j.step(paths, Some(TxnState::BackupVerified), format!("Backup {} created and verified ({} files)", manifest.id, manifest.file_count))?;

    let result = (|| -> Result<()> {
        if let Some(f) = before_staging {
            f(&id)?;
        }
        // Phase E: staging.
        fs::create_dir_all(&staging)?;
        for t in TREES {
            fs::create_dir_all(staging.join(t))?;
        }
        for (n, e) in expected.iter().enumerate() {
            faults.hit(FaultPoint::StagingCopy(n))?;
            let dst = safe_join(&staging, &e.dest_rel)?;
            util::copy_file(&e.source, &dst).with_context(|| format!("staging {}", e.dest_rel))?;
        }
        for d in &empty_dirs {
            fs::create_dir_all(safe_join(&staging, d)?)?;
        }
        verify_tree(&staging, &expected).context("Checking the staged folders")?;
        j.step(paths, Some(TxnState::Staged), format!("Staged {} files", expected.len()))?;

        // Phase F: commit.
        j.step(paths, Some(TxnState::Committing), "Swapping folders")?;
        fs::create_dir_all(&previous)?;
        for (i, t) in TREES.iter().enumerate() {
            let live = db_root.join(t);
            if live.exists() {
                j.step(paths, None, format!("Parking original {t}"))?;
                fs::rename(&live, previous.join(t)).with_context(|| format!("moving the original {t} folder aside (is a file open in another program?)"))?;
                j.step(paths, None, format!("Parked original {t}"))?;
            }
            faults.hit(FaultPoint::AfterParkOriginal(i))?;
            fs::rename(staging.join(t), &live).with_context(|| format!("moving the new {t} folder into place"))?;
            j.step(paths, None, format!("Placed new {t}"))?;
            faults.hit(FaultPoint::AfterPlaceNew(i))?;
        }

        // Phase G: validation.
        faults.hit(FaultPoint::Validation)?;
        verify_tree(db_root, &expected).context("Checking the new folders")?;
        let fp = inventory::installed_fingerprint(db_root)?;
        if fp != installed_fingerprint {
            bail!("The Installed folder changed during the operation. Restoring the original folders to be safe.");
        }
        if !backup::verify_backup(paths, &manifest.id)? {
            bail!("The backup no longer matches its manifest.");
        }
        j.step(paths, Some(TxnState::Committed), "New folders validated")?;
        Ok(())
    })();

    if let Err(e) = result {
        if e.downcast_ref::<Crash>().is_some() {
            // Simulated power cut: leave everything exactly as it is.
            return Err(e);
        }
        j.error = Some(format!("{e:#}"));
        j.save(paths)?;
        let rb = rollback(paths, &mut j);
        let msg = match rb {
            Ok(()) => "Your original folders were restored. Nothing was lost.".to_string(),
            Err(r) => format!(
                "Restoring the original folders also failed: {r:#}. Your backup {} is safe. Use Backups > Restore.",
                j.backup_id.clone().unwrap_or_default()
            ),
        };
        return Err(e.context(msg));
    }

    // Clean up: the backup holds the originals, the new trees are verified.
    let _ = util::remove_dir_all_force(&previous);
    let _ = util::remove_dir_all_force(&staging);
    j.step(paths, Some(TxnState::Done), "Finished")?;
    Ok(TxnReport {
        id,
        action: action.to_string(),
        backup_id: j.backup_id.clone(),
        files_written: expected.len(),
        entries_moved,
        validated: true,
        log: j.log.clone(),
        renamed_ids,
    })
}

/// Check that `root` holds exactly the expected files (inside Effects and Generators)
/// with the expected bytes.
pub fn verify_tree(root: &Path, expected: &[Expected]) -> Result<()> {
    let mut actual = Vec::new();
    for t in TREES {
        for f in backup::list_files(&root.join(t))? {
            actual.push((format!("{t}/{}", f.rel_path), f.sha256));
        }
    }
    let mut want: Vec<(String, String)> = expected.iter().map(|e| (e.dest_rel.clone(), e.sha256.clone())).collect();
    actual.sort();
    want.sort();
    if actual.len() != want.len() {
        bail!("Expected {} files but found {}.", want.len(), actual.len());
    }
    for (a, w) in actual.iter().zip(want.iter()) {
        if a.0 != w.0 {
            bail!("Unexpected file {} (expected {}).", a.0, w.0);
        }
        if a.1 != w.1 {
            bail!("File {} does not match the original.", a.0);
        }
    }
    Ok(())
}

/// Put the original trees back, using the journal and what is on disk.
pub fn rollback(paths: &AppPaths, j: &mut Journal) -> Result<()> {
    let db_root = PathBuf::from(&j.db_root);
    let staging = PathBuf::from(&j.staging_dir);
    let previous = PathBuf::from(&j.previous_dir);
    j.step(paths, None, "Rolling back")?;
    for t in TREES.iter().rev() {
        let live = db_root.join(t);
        let parked = previous.join(t);
        let had = j.had_original.get(*t).copied().unwrap_or(true);
        if parked.exists() {
            if live.exists() {
                fs::create_dir_all(&staging)?;
                let discard = staging.join(format!("{t}.discarded"));
                fs::rename(&live, &discard).with_context(|| format!("moving the new {t} folder away"))?;
            }
            fs::rename(&parked, &live).with_context(|| format!("restoring the original {t} folder"))?;
            j.step(paths, None, format!("Restored original {t}"))?;
        } else if !had && live.exists() && j.state >= TxnState::Committing {
            // There was no such folder before; remove the one we created.
            util::remove_dir_all_force(&live)?;
        }
    }
    // Sanity check: originals are back where they belong.
    for t in TREES {
        if j.had_original.get(t).copied().unwrap_or(false) && !db_root.join(t).exists() {
            bail!("The original {t} folder is missing after rollback.");
        }
    }
    let _ = util::remove_dir_all_force(&staging);
    let _ = util::remove_dir_all_force(&previous);
    j.step(paths, Some(TxnState::RolledBack), "Rollback finished")?;
    Ok(())
}

/// Journals left behind by a crash or power cut.
pub fn pending(paths: &AppPaths) -> Result<Vec<Journal>> {
    let mut out = Vec::new();
    if !paths.journals().exists() {
        return Ok(out);
    }
    for item in fs::read_dir(paths.journals())? {
        let p = item?.path();
        if p.extension().is_some_and(|e| e == "json") {
            if let Ok(j) = serde_json::from_str::<Journal>(&fs::read_to_string(&p)?) {
                if !matches!(j.state, TxnState::Done | TxnState::RolledBack | TxnState::Failed) {
                    out.push(j);
                }
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// Finish or undo interrupted transactions. A transaction that was fully validated is
/// finished (just cleaned up). Anything earlier is rolled back to the original folders.
pub fn recover(paths: &AppPaths) -> Result<Vec<String>> {
    let mut messages = Vec::new();
    for mut j in pending(paths)? {
        if j.state >= TxnState::Committed {
            let _ = util::remove_dir_all_force(Path::new(&j.previous_dir));
            let _ = util::remove_dir_all_force(Path::new(&j.staging_dir));
            j.step(paths, Some(TxnState::Done), "Recovered: the change had completed, cleaned up")?;
            messages.push(format!("The organization from {} had finished. Cleaned up leftover files.", j.created_at));
        } else {
            rollback(paths, &mut j)?;
            messages.push(format!("An interrupted organization from {} was undone. Your original folders are back.", j.created_at));
        }
    }
    Ok(messages)
}

pub fn history(paths: &AppPaths) -> Result<Vec<Journal>> {
    let mut out = Vec::new();
    if !paths.journals().exists() {
        return Ok(out);
    }
    for item in fs::read_dir(paths.journals())? {
        let p = item?.path();
        if p.extension().is_some_and(|e| e == "json") {
            if let Ok(j) = serde_json::from_str::<Journal>(&fs::read_to_string(&p)?) {
                out.push(j);
            }
        }
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(out)
}

// ---------------------------------------------------------------------------
// High level actions
// ---------------------------------------------------------------------------

/// Apply an approved plan to the real database.
pub fn apply_plan(db_root: &Path, inv: &Inventory, plan: &Plan, paths: &AppPaths, host: &dyn Host, faults: &Faults) -> Result<TxnReport> {
    if plan.is_blocked() {
        bail!("This plan has problems that must be fixed first:\n{}", plan.blockers.join("\n"));
    }
    // Make sure the database is exactly what the preview was based on.
    let now = inventory::scan(db_root)?;
    if signature(&now) != signature(inv) {
        bail!("Your plugin database changed since the preview (FL Studio or another program edited it). Please scan again and review the new preview.");
    }
    let expected = expected_from_plan(db_root, inv, plan)?;
    let renamed_ids = plan
        .items
        .iter()
        .filter(|i| i.status == ItemStatus::Rename)
        .map(|i| (i.entry_id.clone(), format!("{}:{}", i.kind.key(), i.new_stem.to_lowercase())))
        .collect();
    let moved = plan.items.iter().filter(|i| matches!(i.status, ItemStatus::Move | ItemStatus::Rename)).count();
    let paths_c = paths.clone();
    run(TxnInput {
        action: "organize",
        db_root,
        paths,
        host,
        faults,
        expected,
        empty_dirs: plan.empty_folders.clone(),
        installed_fingerprint: inv.installed_fingerprint.clone(),
        entries_moved: moved,
        renamed_ids,
        before_staging: Some(Box::new(move |id: &str| store_hidden(db_root, &paths_c, id, plan))),
    })
}

/// Put the Effects and Generators folders back exactly as they were in a backup.
/// The Installed folder is never touched. A fresh backup of the current state is made first.
pub fn restore_backup(db_root: &Path, backup_id: &str, paths: &AppPaths, host: &dyn Host, faults: &Faults) -> Result<TxnReport> {
    if !backup::verify_backup(paths, backup_id)? {
        bail!("Backup {backup_id} is damaged (its files do not match its manifest). Choose another backup.");
    }
    let m = backup::read_manifest(paths, backup_id)?;
    let data = backup::backup_dir(paths, backup_id).join(backup::DATA_DIR);
    let mut expected = Vec::new();
    for f in &m.files {
        let top = f.rel_path.split('/').next().unwrap_or("");
        if TREES.contains(&top) {
            expected.push(Expected { source: safe_join(&data, &f.rel_path)?, dest_rel: f.rel_path.clone(), sha256: f.sha256.clone() });
        }
    }
    let empty_dirs = backup::read_empty_dirs(paths, backup_id)
        .into_iter()
        .filter(|d| TREES.iter().any(|t| d.starts_with(&format!("{t}/"))))
        .collect();
    let fp = inventory::installed_fingerprint(db_root)?;
    run(TxnInput {
        action: "restore",
        db_root,
        paths,
        host,
        faults,
        expected,
        empty_dirs,
        installed_fingerprint: fp,
        entries_moved: 0,
        renamed_ids: BTreeMap::new(),
        before_staging: None,
    })
}

/// Undo the most recent organize or restore by restoring the backup taken just before it.
pub fn undo_last(db_root: &Path, paths: &AppPaths, host: &dyn Host, faults: &Faults) -> Result<TxnReport> {
    let last = history(paths)?
        .into_iter()
        .find(|j| j.state == TxnState::Done && Path::new(&j.db_root) == db_root)
        .ok_or_else(|| anyhow!("There is nothing to undo yet."))?;
    let id = last.backup_id.ok_or_else(|| anyhow!("The last change has no backup recorded."))?;
    restore_backup(db_root, &id, paths, host, faults)
}

/// A cheap fingerprint of the Effects and Generators trees, to detect outside changes.
pub fn signature(inv: &Inventory) -> String {
    let mut lines: Vec<String> = inventory::all_tree_files(inv).iter().map(|f| format!("{}|{}", f.rel_path.to_lowercase(), f.sha256)).collect();
    lines.sort();
    lines.push(inv.installed_fingerprint.clone());
    util::sha256_str(&lines.join("\n"))
}
