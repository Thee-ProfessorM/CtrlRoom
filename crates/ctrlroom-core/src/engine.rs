//! One object that ties everything together for the app and the command line tool.

use crate::backup::{self, BackupSummary};
use crate::classify::{self, Rules};
use crate::daw::Daw;
use crate::detect::{self, Candidate, DetectEnv};
use crate::duplicates::{self, DuplicateGroup};
use crate::env::{AppPaths, Host};
use crate::inventory;
use crate::model::*;
use crate::plan::{self, LayoutSettings, Plan};
use crate::store::{Collection, ScanDiff, Store};
use crate::txn::{self, Faults, Journal, TxnReport};
use anyhow::{anyhow, bail, Result};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppSettings {
    pub db_path: Option<String>,
    pub layout: Option<LayoutSettings>,
    pub backups_dir: Option<String>,
    pub view: Option<String>,
    /// Folders with FL Studio projects, read to learn which plugins are used. None = FL's default.
    #[serde(default)]
    pub project_dirs: Option<Vec<String>>,
}

/// A plugin entry CtrlRoom took out of FL Studio's folders (kept in its hidden store and backup).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Removed {
    pub name: String,
    pub folder: String,
    pub removed_at: String,
    pub backup_id: Option<String>,
    pub stored_in: String,
}

/// What the interface shows for each entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    #[serde(flatten)]
    pub c: Classification,
    pub stem: String,
    pub rel_dir: String,
    pub files: Vec<String>,
    pub has_thumbnail: bool,
    pub has_custom_artwork: bool,
    pub first_seen: Option<String>,
    pub is_new: bool,
    pub proposed_dir: Option<String>,
    pub proposed_name: Option<String>,
    pub collections: Vec<i64>,
    /// Save date of the newest project that uses this plugin, if projects were read.
    pub last_used: Option<String>,
    /// How many projects use it.
    pub used_in: u32,
    pub last_project: Option<String>,
    /// For programs CtrlRoom only browses: where the plugin lives (never changed).
    #[serde(default)]
    pub location: Option<String>,
    /// Pro Tools: the plugin sits in "Plug-Ins (Unused)", so Pro Tools does not load it.
    #[serde(default)]
    pub turned_off: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Library {
    pub root: String,
    pub items: Vec<LibraryItem>,
    pub problems: Vec<Problem>,
    pub installed_count: usize,
    pub loose_files: usize,
    pub diff: ScanDiff,
    pub last_scan: Option<String>,
    pub pending_changes: usize,
}

/// A change requested from the interface for one or more entries.
/// For text fields: `None` = leave alone, `Some("")` = set to unknown/empty.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Patch {
    pub manufacturer: Option<String>,
    pub category: Option<String>,
    pub subcategory: Option<String>,
    pub notes: Option<String>,
    pub favorite: Option<bool>,
    pub custom_folder: Option<String>,
    pub hidden: Option<bool>,
    #[serde(default)]
    pub tags_add: Vec<String>,
    #[serde(default)]
    pub tags_remove: Vec<String>,
    pub tags_set: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Status {
    pub db_path: Option<String>,
    pub db_ok: bool,
    pub fl_running: Vec<String>,
    pub last_scan: Option<String>,
    pub pending_recovery: Vec<String>,
    pub data_dir: String,
    pub backups_dir: String,
    pub layout: LayoutSettings,
    pub version: String,
    /// Which program this engine works with.
    pub daw: Daw,
    /// False for programs where CtrlRoom only shows plugins and never changes files.
    pub can_apply: bool,
}

pub struct Engine {
    pub daw: Daw,
    pub paths: AppPaths,
    pub store: Store,
    pub rules: Rules,
    pub host: Box<dyn Host>,
    inv: Option<Inventory>,
    cls: Vec<Classification>,
    diff: ScanDiff,
    /// Pictures that plugins ship with (VST3 snapshots), by entry id. Read only.
    snaps: HashMap<String, PathBuf>,
}

impl Engine {
    /// FL Studio engine (the original CtrlRoom).
    pub fn open(paths: AppPaths, host: Box<dyn Host>) -> Result<Engine> {
        Engine::open_for(paths, host, Daw::FlStudio)
    }

    /// Where an engine for `daw` keeps its data. FL Studio uses the base folder (as
    /// before), other programs get their own sub folder so corrections never mix.
    pub fn paths_for(base: &AppPaths, daw: Daw) -> AppPaths {
        match daw {
            Daw::FlStudio => base.clone(),
            _ => AppPaths::at(base.data_dir.join(daw.label())),
        }
    }

    /// Engine for one program. `paths` should come from [`Engine::paths_for`].
    pub fn open_for(paths: AppPaths, host: Box<dyn Host>, daw: Daw) -> Result<Engine> {
        paths.ensure()?;
        let store = Store::open(&paths.db_file())?;
        let mut paths = paths;
        let settings: AppSettings = store.get("settings")?.unwrap_or_default();
        if let Some(b) = &settings.backups_dir {
            paths.backups_dir = PathBuf::from(b);
        }
        let rules = Rules::load(Some(&paths.user_rules()))?;
        Ok(Engine { daw, paths, store, rules, host, inv: None, cls: Vec::new(), diff: ScanDiff::default(), snaps: HashMap::new() })
    }

    pub fn settings(&self) -> AppSettings {
        self.store.get("settings").ok().flatten().unwrap_or_default()
    }

    fn save_settings(&self, s: &AppSettings) -> Result<()> {
        self.store.set("settings", s)
    }

    pub fn layout(&self) -> LayoutSettings {
        self.settings().layout.unwrap_or_else(|| LayoutSettings::from_rules(&self.rules))
    }

    pub fn set_layout(&mut self, layout: LayoutSettings) -> Result<()> {
        // Keep the user's corrections pointing at renamed categories.
        let old = self.layout();
        for kind in Kind::all() {
            let (a, b) = match kind {
                Kind::Effect => (&old.effect_categories, &layout.effect_categories),
                Kind::Generator => (&old.generator_categories, &layout.generator_categories),
            };
            if a.len() == b.len() {
                for (x, y) in a.iter().zip(b.iter()) {
                    if x.name != y.name {
                        self.store.rename_category_in_overrides(&x.name, &y.name)?;
                    }
                }
            }
        }
        let mut s = self.settings();
        s.layout = Some(layout);
        self.save_settings(&s)?;
        self.reclassify()
    }

    pub fn set_view(&self, view: &str) -> Result<()> {
        let mut s = self.settings();
        s.view = Some(view.to_string());
        self.save_settings(&s)
    }

    pub fn db_path(&self) -> Option<PathBuf> {
        self.settings().db_path.map(PathBuf::from)
    }

    fn require_db(&self) -> Result<PathBuf> {
        self.db_path().ok_or_else(|| match self.daw {
            Daw::FlStudio => anyhow!("Choose your FL Studio plugin database folder first."),
            Daw::ProTools => anyhow!("Choose your Pro Tools plugin folder first."),
            Daw::Reason => anyhow!("Choose your Reason folder first."),
        })
    }

    /// FL Studio is the only program where CtrlRoom moves files. For the others it is a
    /// browser, so every write path refuses.
    pub fn can_apply(&self) -> bool {
        self.daw == Daw::FlStudio
    }

    fn require_apply(&self) -> Result<()> {
        if !self.can_apply() {
            bail!("CtrlRoom only shows your {} plugins. It does not change any files there.", self.daw.label());
        }
        Ok(())
    }

    pub fn status(&self) -> Status {
        let db = self.db_path();
        Status {
            db_ok: db.as_ref().is_some_and(|p| match self.daw {
                Daw::FlStudio => detect::describe(p, "").looks_valid,
                _ => p.is_dir(),
            }),
            db_path: db.map(|p| p.to_string_lossy().into_owned()),
            fl_running: if self.daw == Daw::FlStudio { self.host.running_fl() } else { Vec::new() },
            last_scan: self.store.last_scan().ok().flatten(),
            pending_recovery: txn::pending(&self.paths).unwrap_or_default().iter().map(|j| j.created_at.clone()).collect(),
            data_dir: self.paths.data_dir.to_string_lossy().into_owned(),
            backups_dir: self.paths.backups_dir.to_string_lossy().into_owned(),
            layout: self.layout(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            daw: self.daw,
            can_apply: self.can_apply(),
        }
    }

    pub fn detect(&self) -> Vec<Candidate> {
        match self.daw {
            Daw::FlStudio => detect::candidates(&DetectEnv::system()),
            Daw::ProTools => crate::protools::candidates().into_iter().map(|c| pt_candidate(c, "Pro Tools default")).collect(),
            Daw::Reason => crate::reason::default_root()
                .map(|p| Candidate { looks_valid: p.is_dir(), path: p.to_string_lossy().into_owned(), source: "Reason default".into(), has_effects: false, has_generators: false, has_installed: false })
                .into_iter()
                .collect(),
        }
    }

    pub fn set_db_path(&mut self, path: &Path) -> Result<Candidate> {
        let c = match self.daw {
            Daw::FlStudio => detect::resolve_user_choice(path)
                .ok_or_else(|| anyhow!("That folder does not look like an FL Studio plugin database. It should contain Effects, Generators or Installed folders."))?,
            Daw::ProTools => {
                let p = crate::protools::resolve_user_choice(path)
                    .ok_or_else(|| anyhow!("That folder has no Pro Tools plugins. Pick the Avid Plug-Ins folder (Common Files > Avid > Audio > Plug-Ins)."))?;
                pt_candidate(crate::protools::describe(&p), "Chosen by you")
            }
            Daw::Reason => {
                if !path.is_dir() {
                    bail!("That folder does not exist.");
                }
                Candidate { path: path.to_string_lossy().into_owned(), source: "Chosen by you".into(), has_effects: false, has_generators: false, has_installed: false, looks_valid: true }
            }
        };
        let mut s = self.settings();
        s.db_path = Some(c.path.clone());
        self.save_settings(&s)?;
        self.inv = None;
        Ok(c)
    }

    pub fn set_backups_dir(&mut self, path: &Path) -> Result<()> {
        std::fs::create_dir_all(path)?;
        let mut s = self.settings();
        s.backups_dir = Some(path.to_string_lossy().into_owned());
        self.save_settings(&s)?;
        self.paths.backups_dir = path.to_path_buf();
        Ok(())
    }

    /// Read-only scan of the database, then classify and remember what is new.
    pub fn scan(&mut self) -> Result<Library> {
        let root = self.require_db()?;
        let inv = match self.daw {
            Daw::FlStudio => inventory::scan(&root)?,
            Daw::ProTools => crate::protools::scan(&root, &self.rules)?,
            Daw::Reason => crate::reason::scan(&root)?,
        };
        let ov = self.store.overrides()?;
        let cls = classify::classify_all(&self.rules, &inv, &ov);
        self.diff = self.store.record_scan(&inv, &cls)?;
        self.snaps = find_snapshots(&inv);
        self.inv = Some(inv);
        self.cls = cls;
        self.library()
    }

    fn reclassify(&mut self) -> Result<()> {
        if let Some(inv) = &self.inv {
            let ov = self.store.overrides()?;
            self.cls = classify::classify_all(&self.rules, inv, &ov);
        }
        Ok(())
    }

    fn inv(&self) -> Result<&Inventory> {
        self.inv.as_ref().ok_or_else(|| anyhow!("Scan your library first."))
    }

    pub fn library(&self) -> Result<Library> {
        let inv = self.inv()?;
        let plan = self.can_apply().then(|| plan::build_plan(inv, &self.cls, &self.layout()));
        let proposed: HashMap<&str, &plan::PlanItem> = plan.iter().flat_map(|p| p.items.iter()).map(|i| (i.entry_id.as_str(), i)).collect();
        let seen = self.store.first_seen()?;
        let collections = self.store.collections()?;
        let art = self.paths.artwork();
        let usage = self.usage();
        let items = inv
            .entries
            .iter()
            .zip(self.cls.iter())
            .map(|(e, c)| {
                let p = proposed.get(e.id.as_str());
                let u = usage.as_ref().and_then(|r| crate::usage::use_for(r, e, c)).unwrap_or_default();
                LibraryItem {
                    last_used: u.last_used,
                    used_in: u.projects,
                    last_project: u.last_project,
                    location: if self.daw == Daw::FlStudio { None } else { e.nfo.get("path").cloned() },
                    turned_off: e.nfo.get("enabled").is_some_and(|v| v == "no"),
                    c: c.clone(),
                    stem: e.stem.clone(),
                    rel_dir: e.rel_dir.clone(),
                    files: e.files.iter().map(|f| f.rel_path.clone()).collect(),
                    has_thumbnail: e.thumbnail.is_some() || self.snaps.contains_key(&e.id),
                    has_custom_artwork: custom_art_path(&art, &e.id).is_some(),
                    first_seen: seen.get(&e.id).map(|s| s.0.clone()),
                    is_new: seen.get(&e.id).is_some_and(|s| !s.1),
                    proposed_dir: p.map(|i| i.to_dir.clone()),
                    proposed_name: p.map(|i| i.new_stem.clone()),
                    collections: collections.iter().filter(|col| col.members.contains(&e.id)).map(|col| col.id).collect(),
                }
            })
            .collect();
        Ok(Library {
            root: inv.root.clone(),
            items,
            problems: inv.problems.clone(),
            installed_count: inv.installed.len(),
            loose_files: inv.loose_files.len(),
            diff: self.diff.clone(),
            last_scan: self.store.last_scan()?,
            pending_changes: plan.iter().flat_map(|p| p.items.iter()).filter(|i| i.status != plan::ItemStatus::Unchanged).count(),
        })
    }

    pub fn update(&mut self, ids: &[String], patch: &Patch) -> Result<Library> {
        for id in ids {
            let mut o = self.store.get_override(id)?;
            if let Some(v) = &patch.manufacturer {
                o.manufacturer = Some(v.trim().to_string());
            }
            if let Some(v) = &patch.category {
                o.category = Some(v.trim().to_string());
                if patch.subcategory.is_none() {
                    o.subcategory = None;
                }
            }
            if let Some(v) = &patch.subcategory {
                o.subcategory = Some(v.trim().to_string());
            }
            if let Some(v) = &patch.notes {
                o.notes = if v.is_empty() { None } else { Some(v.clone()) };
            }
            if let Some(v) = patch.favorite {
                o.favorite = Some(v);
            }
            if let Some(v) = &patch.custom_folder {
                o.custom_folder = if v.trim().is_empty() { None } else { Some(v.trim().to_string()) };
            }
            if let Some(v) = patch.hidden {
                o.hidden = if v { Some(true) } else { None };
            }
            if patch.tags_set.is_some() || !patch.tags_add.is_empty() || !patch.tags_remove.is_empty() {
                let current = self.cls.iter().find(|c| &c.entry_id == id).map(|c| c.tags.clone()).unwrap_or_default();
                let mut tags = patch.tags_set.clone().unwrap_or(current);
                for t in &patch.tags_add {
                    let t = t.trim().to_lowercase();
                    if !t.is_empty() && !tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                        tags.push(t);
                    }
                }
                tags.retain(|t| !patch.tags_remove.iter().any(|r| r.eq_ignore_ascii_case(t)));
                o.tags = Some(tags);
            }
            self.store.set_override(id, &o)?;
        }
        self.store.mark_reviewed(ids)?;
        self.reclassify()?;
        self.library()
    }

    /// Forget the user's corrections and go back to automatic classification.
    pub fn reset(&mut self, ids: &[String]) -> Result<Library> {
        for id in ids {
            // Favorites and notes are personal, not classification. Keep them.
            let old = self.store.get_override(id)?;
            let keep = Override { favorite: old.favorite, notes: old.notes, ..Default::default() };
            self.store.set_override(id, &keep)?;
        }
        self.reclassify()?;
        self.library()
    }

    pub fn mark_reviewed(&mut self, ids: &[String]) -> Result<Library> {
        self.store.mark_reviewed(ids)?;
        self.library()
    }

    pub fn plan(&self) -> Result<Plan> {
        self.require_apply()?;
        Ok(plan::build_plan(self.inv()?, &self.cls, &self.layout()))
    }

    pub fn duplicates(&self) -> Result<Vec<DuplicateGroup>> {
        Ok(duplicates::find(self.inv()?, &self.cls))
    }

    /// Apply the current plan to the real FL Studio folders.
    pub fn apply(&mut self, faults: &Faults) -> Result<TxnReport> {
        self.require_apply()?;
        let root = self.require_db()?;
        let plan = self.plan()?;
        if !plan.has_changes() {
            bail!("Your folders already match the plan. Nothing to do.");
        }
        let inv = self.inv()?.clone();
        let report = txn::apply_plan(&root, &inv, &plan, &self.paths, self.host.as_ref(), faults)?;
        // Removed entries are gone from FL Studio now. Forget the "remove" mark, so a copy
        // brought back later with Undo or a backup shows up as a normal plugin again.
        let mut removed: Vec<Removed> = self.store.get("removed")?.unwrap_or_default();
        for i in plan.items.iter().filter(|i| i.status == plan::ItemStatus::Hide) {
            let mut o = self.store.get_override(&i.entry_id)?;
            o.hidden = None;
            if o == Override::default() {
                self.store.clear_override(&i.entry_id)?;
            } else {
                self.store.set_override(&i.entry_id, &o)?;
            }
            removed.push(Removed {
                name: i.name.clone(),
                folder: i.from_dir.clone(),
                removed_at: crate::util::now_iso(),
                backup_id: report.backup_id.clone(),
                stored_in: self.paths.hidden().join(&report.id).to_string_lossy().into_owned(),
            });
        }
        self.store.set("removed", &removed)?;
        self.after_txn(&report)?;
        Ok(report)
    }

    /// Plugins removed from FL Studio by CtrlRoom, newest last.
    pub fn removed(&self) -> Vec<Removed> {
        self.store.get("removed").ok().flatten().unwrap_or_default()
    }

    fn after_txn(&mut self, report: &TxnReport) -> Result<()> {
        self.store.migrate_ids(&report.renamed_ids)?;
        self.store.record_transaction(report)?;
        if let Some(id) = &report.backup_id {
            if let Some(b) = backup::list_backups(&self.paths)?.into_iter().find(|b| &b.id == id) {
                self.store.record_backup(&b)?;
            }
        }
        self.scan()?;
        Ok(())
    }

    pub fn backups(&self) -> Result<Vec<BackupSummary>> {
        backup::list_backups(&self.paths)
    }

    pub fn create_backup(&self) -> Result<BackupSummary> {
        self.require_apply()?;
        let root = self.require_db()?;
        let m = backup::create_backup(&root, &self.paths, self.host.as_ref(), "Manual backup", None, &Default::default())?;
        let s = backup::list_backups(&self.paths)?.into_iter().find(|b| b.id == m.id).ok_or_else(|| anyhow!("backup vanished"))?;
        self.store.record_backup(&s)?;
        Ok(s)
    }

    pub fn verify_backup(&self, id: &str) -> Result<bool> {
        backup::verify_backup(&self.paths, id)
    }

    pub fn restore(&mut self, id: &str, faults: &Faults) -> Result<TxnReport> {
        self.require_apply()?;
        let root = self.require_db()?;
        let r = txn::restore_backup(&root, id, &self.paths, self.host.as_ref(), faults)?;
        self.after_txn(&r)?;
        Ok(r)
    }

    pub fn undo(&mut self, faults: &Faults) -> Result<TxnReport> {
        self.require_apply()?;
        let root = self.require_db()?;
        let r = txn::undo_last(&root, &self.paths, self.host.as_ref(), faults)?;
        self.after_txn(&r)?;
        Ok(r)
    }

    pub fn delete_backup(&self, id: &str) -> Result<()> {
        backup::delete_backup(&self.paths, id)
    }

    pub fn recover(&mut self) -> Result<Vec<String>> {
        let m = txn::recover(&self.paths)?;
        if self.db_path().is_some() && !m.is_empty() {
            let _ = self.scan();
        }
        Ok(m)
    }

    pub fn history(&self) -> Result<Vec<Journal>> {
        txn::history(&self.paths)
    }

    /// Artwork for an entry as a data URL: the user's own image first, then FL Studio's.
    pub fn thumbnail(&self, id: &str) -> Result<Option<String>> {
        let path = if let Some(p) = custom_art_path(&self.paths.artwork(), id) {
            Some(p)
        } else {
            let inv = self.inv()?;
            let e = inv.entries.iter().find(|e| e.id == id).ok_or_else(|| anyhow!("unknown entry"))?;
            match &e.thumbnail {
                Some(t) => Some(crate::util::safe_join(Path::new(&inv.root), t)?),
                None => self.snaps.get(id).cloned(),
            }
        };
        let Some(path) = path else { return Ok(None) };
        let bytes = std::fs::read(&path)?;
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mime = match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            _ => "image/bmp",
        };
        Ok(Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
    }

    pub fn set_custom_artwork(&self, id: &str, image: Option<&Path>) -> Result<()> {
        let dir = self.paths.artwork();
        if let Some(old) = custom_art_path(&dir, id) {
            std::fs::remove_file(old)?;
        }
        if let Some(src) = image {
            let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !["png", "jpg", "jpeg", "bmp", "gif", "webp"].contains(&ext.as_str()) {
                bail!("Please choose a PNG, JPEG or BMP image.");
            }
            std::fs::copy(src, dir.join(format!("{}.{ext}", art_key(id))))?;
        }
        Ok(())
    }

    /// Words to search online for an entry's picture.
    pub fn art_query(&self, id: &str) -> Result<String> {
        let c = self.cls.iter().find(|c| c.entry_id == id).ok_or_else(|| anyhow!("unknown entry"))?;
        Ok(crate::art::search_query(&c.display_name, c.manufacturer.as_deref()))
    }

    /// Save a picture the user picked (for example from the online search) as the entry's
    /// artwork. Written only to CtrlRoom's own artwork folder, never to FL Studio's folders.
    pub fn save_artwork_bytes(&self, id: &str, bytes: &[u8]) -> Result<()> {
        if !self.cls.iter().any(|c| c.entry_id == id) {
            bail!("unknown entry");
        }
        if bytes.len() > crate::art::MAX_IMAGE_BYTES {
            bail!("That picture is too big.");
        }
        let Some(ext) = crate::art::image_ext(bytes) else { bail!("That link is not a picture CtrlRoom can use.") };
        let dir = self.paths.artwork();
        if let Some(old) = custom_art_path(&dir, id) {
            std::fs::remove_file(old)?;
        }
        std::fs::write(dir.join(format!("{}.{ext}", art_key(id))), bytes)?;
        Ok(())
    }

    /// Ids of entries with no picture at all (no own picture, no FL thumbnail, no shipped picture).
    pub fn missing_art(&self) -> Result<Vec<String>> {
        let inv = self.inv()?;
        let art = self.paths.artwork();
        Ok(inv
            .entries
            .iter()
            .filter(|e| e.thumbnail.is_none() && !self.snaps.contains_key(&e.id) && custom_art_path(&art, &e.id).is_none())
            .map(|e| e.id.clone())
            .collect())
    }

    /// Plugins with no category that the user has not set by hand: the ones worth looking up online.
    pub fn lookup_targets(&self) -> Vec<String> {
        self.cls.iter().filter(|c| c.category.is_none() && !c.overridden && !c.hidden).map(|c| c.entry_id.clone()).collect()
    }

    /// Words to search the web for, to learn what a plugin does.
    pub fn lookup_query(&self, id: &str) -> Result<String> {
        let c = self.cls.iter().find(|c| c.entry_id == id).ok_or_else(|| anyhow!("unknown entry"))?;
        Ok(crate::lookup::search_query(&c.display_name, c.manufacturer.as_deref()))
    }

    /// Turn web search results into a suggested category. Nothing is saved here.
    pub fn lookup_suggest(&self, id: &str, hits: &[crate::lookup::WebHit]) -> Result<Option<crate::lookup::Suggestion>> {
        let c = self.cls.iter().find(|c| c.entry_id == id).ok_or_else(|| anyhow!("unknown entry"))?;
        let allowed: Vec<String> = self.rules.categories_for(c.kind).iter().map(|d| d.name.clone()).collect();
        Ok(crate::lookup::suggest(c.kind, &c.display_name, hits, &allowed))
    }

    /// Folders to read FL Studio projects from: the user's choice, or FL's default Projects folder.
    pub fn project_dirs(&self) -> Vec<PathBuf> {
        if let Some(d) = self.settings().project_dirs {
            return d.into_iter().map(PathBuf::from).collect();
        }
        self.db_path().and_then(|db| crate::usage::default_project_dir(&db)).into_iter().collect()
    }

    pub fn set_project_dirs(&self, dirs: Vec<String>) -> Result<()> {
        let mut s = self.settings();
        s.project_dirs = Some(dirs);
        self.save_settings(&s)
    }

    /// The last project reading, if any.
    pub fn usage(&self) -> Option<crate::usage::UsageReport> {
        if self.daw != Daw::FlStudio {
            return None;
        }
        self.store.get("usage").ok().flatten()
    }

    pub fn save_usage(&self, r: &crate::usage::UsageReport) -> Result<()> {
        self.store.set("usage", r)
    }

    /// Read the project folders now (read only) and remember the result.
    pub fn scan_projects(&self) -> Result<crate::usage::UsageReport> {
        if self.daw != Daw::FlStudio {
            bail!("Reading projects works for FL Studio only for now.");
        }
        let dirs = self.project_dirs();
        if dirs.is_empty() {
            bail!("CtrlRoom could not find your FL Studio projects folder. Choose it in Settings.");
        }
        let r = crate::usage::build_report(&dirs);
        self.save_usage(&r)?;
        Ok(r)
    }

    pub fn collections(&self) -> Result<Vec<Collection>> {
        self.store.collections()
    }

    pub fn rules_categories(&self) -> &classify::CategoryRules {
        &self.rules.categories
    }
}

fn find_snapshots(inv: &Inventory) -> HashMap<String, PathBuf> {
    inv.entries
        .iter()
        .filter_map(|e| {
            let path = e.fst.as_ref()?.path.as_deref()?;
            crate::art::vst3_snapshots(path).into_iter().next().map(|p| (e.id.clone(), p))
        })
        .collect()
}

fn art_key(id: &str) -> String {
    crate::util::sha256_str(id)[..24].to_string()
}

fn custom_art_path(dir: &Path, id: &str) -> Option<PathBuf> {
    let k = art_key(id);
    ["png", "jpg", "jpeg", "bmp", "gif", "webp"].iter().map(|e| dir.join(format!("{k}.{e}"))).find(|p| p.exists())
}

fn pt_candidate(c: crate::protools::PtCandidate, source: &str) -> Candidate {
    Candidate {
        looks_valid: c.exists && c.plugin_count + c.unused_count > 0,
        path: c.path,
        source: source.to_string(),
        has_effects: false,
        has_generators: false,
        has_installed: false,
    }
}
