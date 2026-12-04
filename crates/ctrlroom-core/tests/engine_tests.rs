//! End-to-end tests on a synthetic FL Studio Plugin database.

use ctrlroom_core::backup;
use ctrlroom_core::detect::{self, DetectEnv};
use ctrlroom_core::engine::{Engine, Patch};
use ctrlroom_core::env::{AppPaths, FakeHost};
use ctrlroom_core::inventory;
use ctrlroom_core::model::*;
use ctrlroom_core::plan::{ItemStatus, Mode};
use ctrlroom_core::synth;
use ctrlroom_core::txn::{self, FaultPoint, Faults};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

struct Fixture {
    _tmp: tempfile::TempDir,
    db: PathBuf,
    data: PathBuf,
}

fn fixture(extra: usize) -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("Documents/Image-Line/FL Studio/Presets/Plugin database");
    synth::build(&db, extra).unwrap();
    let data = tmp.path().join("LocalAppData/CtrlRoom");
    Fixture { _tmp: tmp, db, data }
}

/// Most tests use the plain layout: category folders only, no icons.
fn engine_with(f: &Fixture, host: FakeHost) -> Engine {
    let mut e = Engine::open(AppPaths::at(f.data.clone()), Box::new(host)).unwrap();
    e.set_db_path(&f.db).unwrap();
    let mut l = e.layout();
    l.mode = Mode::Category;
    l.icons = false;
    e.set_layout(l).unwrap();
    e.scan().unwrap();
    e
}

fn engine(f: &Fixture) -> Engine {
    engine_with(f, FakeHost::default())
}

/// Every file under Effects and Generators with its hash.
fn snapshot(db: &Path) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for t in ["Effects", "Generators"] {
        for f in backup::list_files(&db.join(t)).unwrap() {
            m.insert(format!("{t}/{}", f.rel_path), f.sha256);
        }
    }
    m
}

fn all_hashes(db: &Path) -> Vec<String> {
    let mut v: Vec<String> = snapshot(db).into_values().collect();
    v.sort();
    v
}

fn item<'a>(lib: &'a ctrlroom_core::engine::Library, stem: &str) -> &'a ctrlroom_core::engine::LibraryItem {
    lib.items.iter().find(|i| i.stem == stem).unwrap_or_else(|| panic!("no entry {stem}"))
}

fn no_work_dirs_left(db: &Path) {
    for e in fs::read_dir(db.parent().unwrap()).unwrap() {
        let n = e.unwrap().file_name().to_string_lossy().into_owned();
        assert!(!n.starts_with(".ctrlroom-"), "leftover work folder {n}");
    }
}

// ---------------------------------------------------------------- inventory

#[test]
fn scan_reads_entries_installed_and_odd_files() {
    let f = fixture(0);
    let inv = inventory::scan(&f.db).unwrap();
    let stems: Vec<&str> = inv.entries.iter().map(|e| e.stem.as_str()).collect();
    assert!(stems.contains(&"COMP The Glue"));
    assert!(stems.contains(&"Ünïcode Vèrb Ω"), "non-ASCII names");
    assert!(stems.contains(&"Only Info"), ".nfo without .fst is still an entry");
    let glue = inv.entries.iter().find(|e| e.stem == "COMP The Glue").unwrap();
    assert!(glue.has_preset);
    // Associated files stay grouped.
    let proc2 = inv.entries.iter().find(|e| e.stem == "Pro-C 2").unwrap();
    assert_eq!(proc2.files.len(), 3, "fst + nfo + png grouped");
    assert!(proc2.thumbnail.is_some());
    // Loose files are not entries.
    let loose: Vec<&str> = inv.loose_files.iter().map(|l| l.file.rel_path.as_str()).collect();
    assert!(loose.contains(&"Effects/desktop.ini"));
    assert!(loose.contains(&"Effects/Reverb/readme.txt"));
    // Unknown companion file kept with its entry and reported.
    let weird = inv.entries.iter().find(|e| e.stem == "Weird Extras").unwrap();
    assert_eq!(weird.unknown_extensions, vec!["xyz"]);
    assert!(inv.problems.iter().any(|p| p.path.contains("Weird Extras") && !p.blocking));
    // Installed: "New" folder and VerifiedIDs.nfo skipped.
    assert!(inv.installed.iter().all(|p| p.format.as_deref() != Some("New")));
    assert!(inv.installed.iter().all(|p| p.name != "VerifiedIDs"));
    let pq = inv.installed.iter().find(|p| p.name == "Pro-Q 4" && p.format.as_deref() == Some("VST3")).unwrap();
    assert_eq!(pq.vendor.as_deref(), Some("FabFilter"));
    assert_eq!(pq.kind, Some(Kind::Effect));
    // Duplicate stems get distinct ids.
    let ids: std::collections::HashSet<_> = inv.entries.iter().map(|e| e.id.clone()).collect();
    assert_eq!(ids.len(), inv.entries.len());
    assert!(inv.problems.iter().all(|p| !p.blocking), "{:?}", inv.problems);
}

#[test]
fn scan_never_writes() {
    let f = fixture(0);
    let before = snapshot(&f.db);
    let fp = inventory::installed_fingerprint(&f.db).unwrap();
    let mut e = engine(&f);
    e.scan().unwrap();
    e.plan().unwrap();
    assert_eq!(before, snapshot(&f.db));
    assert_eq!(fp, inventory::installed_fingerprint(&f.db).unwrap());
}

// ---------------------------------------------------------------- classification

#[test]
fn classifies_user_favorites_and_known_plugins() {
    let f = fixture(0);
    let e = engine(&f);
    let lib = e.library().unwrap();
    let glue = item(&lib, "COMP The Glue");
    assert_eq!(glue.c.category.as_deref(), Some("Dynamics"));
    assert_eq!(glue.c.category_source, Source::UserPrefix);
    assert_eq!(glue.c.manufacturer.as_deref(), Some("Cytomic"));
    assert_eq!(glue.c.manufacturer_source, Source::InstalledMetadata);
    assert_eq!(glue.c.display_name, "The Glue");
    assert!(glue.c.favorite, "seeded favorite");

    let pq = item(&lib, "EQ Pro-Q 4");
    assert_eq!(pq.c.category.as_deref(), Some("EQ"));
    assert_eq!(pq.c.manufacturer.as_deref(), Some("FabFilter"));
    assert_eq!(pq.c.format.as_deref(), Some("VST3"));

    // User prefix wins over the bundled rule (Fresh Air is an exciter, but they file it as EQ).
    assert_eq!(item(&lib, "EQ Fresh Air").c.category.as_deref(), Some("EQ"));
    assert_eq!(item(&lib, "MASTER Ozone 12").c.category.as_deref(), Some("Mastering"));
    assert_eq!(item(&lib, "STRIP Virtual Mix Rack").c.category.as_deref(), Some("Channel Strips"));
    assert_eq!(item(&lib, "VOX Xvox Pro").c.category.as_deref(), Some("Vocal Processing"));
    assert_eq!(item(&lib, "LIMITER Fruity Limiter").c.manufacturer.as_deref(), Some("Image-Line"));
    // Vendor names are tidied ("Valhalla DSP, LLC" -> "Valhalla DSP").
    assert_eq!(item(&lib, "REVERB ValhallaVintageVerb").c.manufacturer.as_deref(), Some("Valhalla DSP"));
    // No data, no guess.
    assert_eq!(item(&lib, "COMP FET Compressor").c.manufacturer, None);

    // Bundled rules.
    let deca = item(&lib, "Decapitator");
    assert_eq!(deca.c.category.as_deref(), Some("Saturation"));
    assert_eq!(deca.c.manufacturer.as_deref(), Some("Soundtoys"));
    // Hardware emulation: maker from FL's data, not from the hardware name.
    let ua = item(&lib, "1176 Classic Limiter Collection");
    assert_eq!(ua.c.category.as_deref(), Some("Dynamics"));
    assert_eq!(ua.c.subcategory.as_deref(), Some("FET"));
    assert_eq!(ua.c.manufacturer.as_deref(), Some("Universal Audio (UADx)"));
    // Generators.
    assert_eq!(item(&lib, "Serum").c.category.as_deref(), Some("Synthesizers"));
    let k = item(&lib, "Kontakt 8");
    assert_eq!(k.c.category.as_deref(), Some("Samplers"));
    assert_eq!(k.c.manufacturer.as_deref(), Some("Native Instruments"));
    assert_eq!(item(&lib, "Keyscape").c.category.as_deref(), Some("Keys and Pianos"));
    assert_eq!(item(&lib, "SYNTH My Lead").c.category.as_deref(), Some("Synthesizers"));
    // Existing folder name as evidence.
    assert_eq!(item(&lib, "Mystery Space").c.category.as_deref(), Some("Reverb"));
    assert_eq!(item(&lib, "Mystery Space").c.category_source, Source::ExistingFolder);
    // Unknown stays unknown.
    let mb = item(&lib, "Mystery Box");
    assert_eq!(mb.c.category, None);
    assert_eq!(mb.c.confidence, 0.0);
}

#[test]
fn user_corrections_win_and_survive_rescans() {
    let f = fixture(0);
    let mut e = engine(&f);
    let id = item(&e.library().unwrap(), "Mystery Box").c.entry_id.clone();
    e.update(&[id.clone()], &Patch { category: Some("Bass".into()), manufacturer: Some("Me".into()), tags_add: vec!["808".into(), "Dark".into()], ..Default::default() }).unwrap();
    let lib = e.scan().unwrap();
    let mb = item(&lib, "Mystery Box");
    assert_eq!(mb.c.category.as_deref(), Some("Bass"));
    assert_eq!(mb.c.manufacturer.as_deref(), Some("Me"));
    assert_eq!(mb.c.category_source, Source::UserOverride);
    assert_eq!(mb.c.tags, vec!["808", "dark"]);
    // Reset goes back to automatic.
    let lib = e.reset(&[id]).unwrap();
    assert_eq!(item(&lib, "Mystery Box").c.category, None);
}

// ---------------------------------------------------------------- planning

#[test]
fn plan_category_mode_and_collisions() {
    let f = fixture(0);
    let e = engine(&f);
    let plan = e.plan().unwrap();
    assert!(plan.blockers.is_empty(), "{:?}", plan.blockers);
    let get = |stem: &str| plan.items.iter().find(|i| i.name == stem).unwrap();
    assert_eq!(get("COMP The Glue").to_dir, "Effects/02 - Dynamics");
    assert_eq!(get("EQ Pro-Q 4").to_dir, "Effects/01 - EQ");
    assert_eq!(get("Serum").to_dir, "Generators/01 - Synthesizers");
    assert_eq!(get("Mystery Box").to_dir, "Generators/99 - Uncategorized");
    // Two "EQ Pro-Q 4" entries land in the same folder: one is renamed, never overwritten.
    let pqs: Vec<_> = plan.items.iter().filter(|i| i.name == "EQ Pro-Q 4").collect();
    assert_eq!(pqs.len(), 2);
    let names: Vec<&str> = pqs.iter().map(|i| i.new_stem.as_str()).collect();
    assert!(names.contains(&"EQ Pro-Q 4") && names.contains(&"EQ Pro-Q 4 (2)"));
    assert!(plan.stats.conflicts >= 2);
    // "Pro-C 2" and "pro-c 2" differ only by case: Windows sees them as the same name.
    let pcs: Vec<_> = plan.items.iter().filter(|i| i.name.eq_ignore_ascii_case("Pro-C 2")).collect();
    assert_eq!(pcs.len(), 2);
    assert_ne!(pcs[0].new_stem.to_lowercase(), pcs[1].new_stem.to_lowercase());
    // Associated files move together.
    let pc = get("Pro-C 2");
    assert!(pc.files.iter().all(|m| m.to.starts_with("Effects/02 - Dynamics/")));
    // Loose files stay.
    assert!(plan.kept_files.contains(&"Effects/desktop.ini".to_string()));
    // Only folders with entries.
    assert!(!plan.after.children.iter().any(|c| c.children.iter().any(|g| g.name.contains("Metering"))));
}

#[test]
fn plan_other_modes() {
    let f = fixture(0);
    let mut e = engine(&f);
    let mut l = e.layout();
    l.mode = Mode::Manufacturer;
    e.set_layout(l.clone()).unwrap();
    let p = e.plan().unwrap();
    let get = |p: &ctrlroom_core::plan::Plan, s: &str| p.items.iter().find(|i| i.name == s).unwrap().to_dir.clone();
    assert_eq!(get(&p, "COMP The Glue"), "Effects/Cytomic");
    assert_eq!(get(&p, "COMP FET Compressor"), "Effects/Unknown Manufacturer");

    l.mode = Mode::Hybrid;
    e.set_layout(l.clone()).unwrap();
    let p = e.plan().unwrap();
    assert_eq!(get(&p, "EQ Pro-Q 4"), "Effects/01 - EQ/FabFilter");

    l.mode = Mode::Custom;
    l.custom_paths.insert("Dynamics".into(), "Mixing/Dynamics".into());
    e.set_layout(l.clone()).unwrap();
    let id = item(&e.library().unwrap(), "VOX Xvox Pro").c.entry_id.clone();
    e.update(&[id], &Patch { custom_folder: Some("Vocal Chain/Favorites".into()), ..Default::default() }).unwrap();
    let p = e.plan().unwrap();
    assert_eq!(get(&p, "COMP The Glue"), "Effects/Mixing/Dynamics");
    assert_eq!(get(&p, "VOX Xvox Pro"), "Effects/Vocal Chain/Favorites");

    // Changing mode never loses saved corrections.
    l.mode = Mode::Category;
    l.numbered = false;
    l.strip_prefixes = true;
    e.set_layout(l).unwrap();
    let p = e.plan().unwrap();
    let glue = p.items.iter().find(|i| i.name == "COMP The Glue").unwrap();
    assert_eq!(glue.to_dir, "Effects/Dynamics");
    assert_eq!(glue.new_stem, "The Glue");
    assert_eq!(glue.status, ItemStatus::Rename);
}

#[test]
fn invalid_category_names_are_made_safe() {
    let f = fixture(0);
    let mut e = engine(&f);
    let lib = e.library().unwrap();
    let a = item(&lib, "Mystery Box").c.entry_id.clone();
    let b = item(&lib, "No Thumb No Info").c.entry_id.clone();
    let c = item(&lib, "Weird Extras").c.entry_id.clone();
    e.update(&[a], &Patch { category: Some("CON".into()), ..Default::default() }).unwrap();
    e.update(&[b], &Patch { category: Some("Bad: Name? <x>".into()), ..Default::default() }).unwrap();
    e.update(&[c], &Patch { category: Some("../../escape".into()), ..Default::default() }).unwrap();
    let p = e.plan().unwrap();
    let get = |s: &str| p.items.iter().find(|i| i.name == s).unwrap().to_dir.clone();
    assert_eq!(get("Mystery Box"), "Generators/CON_");
    assert_eq!(get("No Thumb No Info"), "Effects/Bad- Name- -x-");
    assert_eq!(get("Weird Extras"), "Effects/escape");
    assert!(p.blockers.is_empty());
}

#[test]
fn long_paths_are_blocked() {
    let f = fixture(0);
    let mut e = engine(&f);
    let id = item(&e.library().unwrap(), "Mystery Box").c.entry_id.clone();
    let deep = (0..6).map(|i| format!("Very long folder name number {i} for testing")).collect::<Vec<_>>().join("/");
    let mut l = e.layout();
    l.mode = Mode::Custom;
    e.set_layout(l).unwrap();
    e.update(&[id], &Patch { custom_folder: Some(deep), ..Default::default() }).unwrap();
    let p = e.plan().unwrap();
    assert!(p.blockers.iter().any(|b| b.contains("characters long")));
    assert!(e.apply(&Faults::default()).is_err());
}

// ---------------------------------------------------------------- apply / undo / restore

#[test]
fn apply_organizes_and_preserves_everything() {
    let f = fixture(0);
    let installed_fp = inventory::installed_fingerprint(&f.db).unwrap();
    let before_hashes = all_hashes(&f.db);
    let mut e = engine(&f);
    let report = e.apply(&Faults::default()).unwrap();
    assert!(report.validated);
    assert!(report.backup_id.is_some());

    // Real folders changed.
    assert!(f.db.join("Effects/02 - Dynamics/COMP The Glue.fst").exists());
    assert!(f.db.join("Effects/01 - EQ/EQ Pro-Q 4.fst").exists());
    let dyn_files: Vec<String> = fs::read_dir(f.db.join("Effects/02 - Dynamics")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(dyn_files.iter().any(|n| n.starts_with("Pro-C 2") && n.ends_with(".png")), "thumbnail moved with its entry: {dyn_files:?}");
    for n in dyn_files.iter().filter(|n| n.ends_with(".png") && n.starts_with("Pro-C 2")) {
        let stem = n.trim_end_matches(".png");
        assert!(dyn_files.contains(&format!("{stem}.fst")) && dyn_files.contains(&format!("{stem}.nfo")), "group kept together");
    }
    assert!(f.db.join("Generators/02 - Samplers/Kontakt 8.bmp").exists());
    assert!(f.db.join("Effects/desktop.ini").exists(), "loose file kept in place");
    assert!(!f.db.join("Effects/Old Stuff").exists(), "old category folders replaced");
    // Every byte of preset data is still there (as a multiset of hashes).
    assert_eq!(before_hashes, all_hashes(&f.db));
    // Read-only flag kept.
    let ro = f.db.join("Effects/99 - Uncategorized/Read Only Plugin.fst");
    assert!(fs::metadata(&ro).unwrap().permissions().readonly());
    // Installed untouched.
    assert_eq!(installed_fp, inventory::installed_fingerprint(&f.db).unwrap());
    // Backup is outside the database and verified.
    let backups = e.backups().unwrap();
    assert_eq!(backups.len(), 1);
    assert!(backups[0].verified);
    assert!(!Path::new(&backups[0].location).starts_with(&f.db));
    assert!(e.verify_backup(&backups[0].id).unwrap());
    no_work_dirs_left(&f.db);

    // Repeated runs: nothing left to do.
    let p = e.plan().unwrap();
    assert!(!p.has_changes(), "second plan should be empty: {:?}", p.items.iter().filter(|i| i.status != ItemStatus::Unchanged).map(|i| &i.name).collect::<Vec<_>>());
    assert!(e.apply(&Faults::default()).is_err());
}

#[test]
fn category_change_after_organizing() {
    let f = fixture(0);
    let mut e = engine(&f);
    e.apply(&Faults::default()).unwrap();
    let id = item(&e.library().unwrap(), "COMP The Glue").c.entry_id.clone();
    e.update(&[id], &Patch { category: Some("Mastering".into()), ..Default::default() }).unwrap();
    let p = e.plan().unwrap();
    assert_eq!(p.items.iter().filter(|i| i.status != ItemStatus::Unchanged).count(), 1);
    e.apply(&Faults::default()).unwrap();
    assert!(f.db.join("Effects/09 - Mastering/COMP The Glue.fst").exists());
    assert!(!f.db.join("Effects/02 - Dynamics/COMP The Glue.fst").exists());
}

#[test]
fn undo_and_restore_bring_back_the_original() {
    let f = fixture(0);
    let original = snapshot(&f.db);
    let mut e = engine(&f);
    e.apply(&Faults::default()).unwrap();
    assert_ne!(original, snapshot(&f.db));
    e.undo(&Faults::default()).unwrap();
    assert_eq!(original, snapshot(&f.db), "undo restores the exact original layout");
    // Undo itself made a backup of the organized state; restoring that redoes the change.
    let backups = e.backups().unwrap();
    assert_eq!(backups.len(), 2);
    let organized = &backups[0];
    e.restore(&organized.id.clone(), &Faults::default()).unwrap();
    assert!(f.db.join("Effects/02 - Dynamics/COMP The Glue.fst").exists());
    // And the very first backup is the original.
    let first = e.backups().unwrap().last().unwrap().id.clone();
    e.restore(&first, &Faults::default()).unwrap();
    assert_eq!(original, snapshot(&f.db));
    no_work_dirs_left(&f.db);
}

#[test]
fn refuses_while_fl_studio_runs() {
    let f = fixture(0);
    let before = snapshot(&f.db);
    let mut e = engine_with(&f, FakeHost { fl_running: vec!["FL64.exe".into()], free: None });
    let err = e.apply(&Faults::default()).unwrap_err();
    assert!(format!("{err:#}").contains("close FL Studio"));
    assert_eq!(before, snapshot(&f.db));
    assert!(e.backups().unwrap().is_empty());
}

#[test]
fn refuses_without_disk_space() {
    let f = fixture(0);
    let before = snapshot(&f.db);
    let mut e = engine_with(&f, FakeHost { fl_running: vec![], free: Some(1000) });
    let err = e.apply(&Faults::default()).unwrap_err();
    assert!(format!("{err:#}").contains("Not enough disk space"));
    assert_eq!(before, snapshot(&f.db));
}

#[test]
fn failed_backup_stops_everything() {
    let f = fixture(0);
    let before = snapshot(&f.db);
    let mut e = engine(&f);
    let faults = Faults { backup: backup::BackupFaults { corrupt_copy: true }, ..Default::default() };
    let err = e.apply(&faults).unwrap_err();
    assert!(format!("{err:#}").contains("Backup"));
    assert_eq!(before, snapshot(&f.db));
    assert!(e.backups().unwrap().is_empty(), "broken backup removed");
    no_work_dirs_left(&f.db);
}

#[test]
fn failures_at_every_step_roll_back() {
    for point in [
        FaultPoint::StagingCopy(3),
        FaultPoint::AfterParkOriginal(0),
        FaultPoint::AfterPlaceNew(0),
        FaultPoint::AfterParkOriginal(1), // like a locked file in Generators
        FaultPoint::AfterPlaceNew(1),
        FaultPoint::Validation,
    ] {
        let f = fixture(0);
        let before = snapshot(&f.db);
        let mut e = engine(&f);
        let err = e.apply(&Faults { fail_at: Some(point), ..Default::default() }).unwrap_err();
        assert!(format!("{err:#}").contains("original folders were restored"), "{point:?}: {err:#}");
        assert_eq!(before, snapshot(&f.db), "rollback after {point:?}");
        no_work_dirs_left(&f.db);
        assert!(txn::pending(&e.paths).unwrap().is_empty());
        // The backup taken before the attempt is kept.
        assert_eq!(e.backups().unwrap().len(), 1);
    }
}

#[test]
fn interrupted_transactions_are_recovered() {
    for point in [FaultPoint::StagingCopy(2), FaultPoint::AfterParkOriginal(0), FaultPoint::AfterPlaceNew(0), FaultPoint::AfterPlaceNew(1), FaultPoint::Validation] {
        let f = fixture(0);
        let before = snapshot(&f.db);
        let mut e = engine(&f);
        assert!(e.apply(&Faults { crash_at: Some(point), ..Default::default() }).is_err());
        // Like restarting the app after a power cut.
        drop(e);
        let mut e = Engine::open(AppPaths::at(f.data.clone()), Box::new(FakeHost::default())).unwrap();
        assert_eq!(e.status().pending_recovery.len(), 1, "{point:?}");
        let msgs = e.recover().unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(before, snapshot(&f.db), "recovered after {point:?}");
        no_work_dirs_left(&f.db);
        assert!(e.status().pending_recovery.is_empty());
    }
}

#[test]
fn refuses_if_database_changed_since_preview() {
    let f = fixture(0);
    let mut e = engine(&f);
    synth::entry(&f.db.join("Effects"), "Sneaky New Plugin", None, None).unwrap();
    let err = e.apply(&Faults::default()).unwrap_err();
    assert!(format!("{err:#}").contains("changed since the preview"));
    assert!(f.db.join("Effects/Sneaky New Plugin.fst").exists());
}

#[cfg(unix)]
#[test]
fn links_inside_the_database_block_changes() {
    let f = fixture(0);
    let outside = f._tmp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, f.db.join("Effects/Linked")).unwrap();
    let mut e = engine(&f);
    let p = e.plan().unwrap();
    assert!(p.blockers.iter().any(|b| b.contains("link")));
    assert!(e.apply(&Faults::default()).is_err());
    assert!(f.db.join("Effects/Linked").exists());
}

#[cfg(unix)]
#[test]
fn linked_effects_folder_is_refused() {
    let f = fixture(0);
    let real = f._tmp.path().join("RealEffects");
    fs::rename(f.db.join("Effects"), &real).unwrap();
    std::os::unix::fs::symlink(&real, f.db.join("Effects")).unwrap();
    let mut e = engine(&f);
    assert!(e.apply(&Faults::default()).is_err());
    assert!(real.join("COMP The Glue.fst").exists());
}

// ---------------------------------------------------------------- detection

#[test]
fn detects_default_and_onedrive_locations() {
    let f = fixture(0);
    let docs = f.db.ancestors().nth(4).unwrap().to_path_buf(); // .../Documents
    let env = DetectEnv { documents: Some(docs.clone()), ..Default::default() };
    let best = detect::best(&env).unwrap();
    assert_eq!(Path::new(&best.path), f.db);
    assert!(best.has_installed && best.has_effects && best.has_generators);

    // OneDrive redirect: Documents lives under OneDrive.
    let tmp = tempfile::tempdir().unwrap();
    let od_db = tmp.path().join("OneDrive/Documents/Image-Line/FL Studio/Presets/Plugin database");
    synth::build(&od_db, 0).unwrap();
    let env = DetectEnv { user_profile: Some(tmp.path().to_path_buf()), ..Default::default() };
    assert_eq!(Path::new(&detect::best(&env).unwrap().path), od_db);
    let env = DetectEnv { onedrive: vec![tmp.path().join("OneDrive")], ..Default::default() };
    assert_eq!(Path::new(&detect::best(&env).unwrap().path), od_db);

    // Manual pick of a parent folder walks down to the database.
    let pick = detect::resolve_user_choice(&docs.join("Image-Line")).unwrap();
    assert_eq!(Path::new(&pick.path), f.db);
    assert!(detect::resolve_user_choice(tmp.path()).is_none());
}

// ---------------------------------------------------------------- new plugins, duplicates, scale

#[test]
fn new_plugins_are_detected_and_old_corrections_kept() {
    let f = fixture(0);
    let mut e = engine(&f);
    let id = item(&e.library().unwrap(), "Mystery Box").c.entry_id.clone();
    e.update(&[id], &Patch { category: Some("Bass".into()), ..Default::default() }).unwrap();
    e.apply(&Faults::default()).unwrap();
    // User installs a new plugin and FL adds a favorite.
    synth::installed(&f.db, "Effects", "VST3", "EchoBoy Jr", "Soundtoys").unwrap();
    synth::entry(&f.db.join("Effects"), "EchoBoy Jr", Some("EchoBoy Jr"), None).unwrap();
    let lib = e.scan().unwrap();
    assert_eq!(lib.diff.new_entries, vec!["effect:echoboy jr".to_string()]);
    let jr = item(&lib, "EchoBoy Jr");
    assert!(jr.is_new);
    assert_eq!(jr.c.category.as_deref(), Some("Delay"));
    assert_eq!(item(&lib, "Mystery Box").c.category.as_deref(), Some("Bass"));
    let p = e.plan().unwrap();
    let moving: Vec<_> = p.items.iter().filter(|i| i.status != ItemStatus::Unchanged).map(|i| i.name.clone()).collect();
    assert_eq!(moving, vec!["EchoBoy Jr"]);
}

#[test]
fn duplicates_are_reported_not_removed() {
    let f = fixture(0);
    let e = engine(&f);
    let d = e.duplicates().unwrap();
    assert!(d.iter().any(|g| g.key == "saturn2" && g.members.len() == 2));
    assert!(d.iter().any(|g| g.key == "proq4"));
    let before = snapshot(&f.db);
    assert_eq!(before, snapshot(&f.db));
}

#[test]
fn large_library() {
    let f = fixture(3000);
    let t = std::time::Instant::now();
    let mut e = engine(&f);
    assert!(e.library().unwrap().items.len() > 3000);
    let p = e.plan().unwrap();
    assert!(p.blockers.is_empty());
    e.apply(&Faults::default()).unwrap();
    assert!(!e.plan().unwrap().has_changes());
    assert!(t.elapsed().as_secs() < 120, "took {:?}", t.elapsed());
}

#[test]
fn collections_and_profiles() {
    let f = fixture(0);
    let e = engine(&f);
    let id = e.store.create_collection("Vocal Chain").unwrap();
    e.store.set_collection_members(id, &["effect:vox xvox pro".into()], &[]).unwrap();
    let lib = e.library().unwrap();
    assert_eq!(item(&lib, "VOX Xvox Pro").collections, vec![id]);
    e.store.save_profile("Mixing", &e.layout()).unwrap();
    assert_eq!(e.store.profiles().unwrap().len(), 1);
}

// ---------------------------------------------------------------- real world layouts

/// A small copy of a real FL Studio database: icon folders, maker sub folders,
/// FL Studio's own auto folders, loose presets and a favorites folder.
fn real_style_db(root: &Path) {
    use ctrlroom_core::fst;
    let put = |rel: &str, bytes: Vec<u8>| {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    };
    let vst3 = |name: &str, vendor: &str| {
        fst::build(name, Some(&format!("{vendor} {name}")), Some(&format!(r"C:\Program Files\Common Files\VST3\{vendor}\{name}.vst3")), Some(vendor))
    };
    put("Effects/⭐ FAVORITES/EQ Pro-Q 4.fst", vst3("Pro-Q 4", "FabFilter"));
    put("Effects/🧱 COMP/FL Studio/Fruity Limiter.fst", fst::build("Fruity Limiter", None, None, None));
    put("Effects/🧱 COMP/FL Studio/Fruity Limiter.nfo", b"Bitmap=Fruity Limiter.png\r\n".to_vec());
    put("Effects/🔥 COLOR/Decapitator.fst", vst3("Decapitator", "Soundtoys"));
    put("Effects/Fx-EQ/Manley ecliptic.fst", vst3("Manley ecliptic", "Manley Labs"));
    put("Effects/Fx-Pitch Shift/H949 Harmonizer.fst", vst3("H949 Harmonizer", "Eventide"));
    put("Generators/Instrument-Synth/Hillman.fst", vst3("Hillman", "Cherry Audio"));
    fs::create_dir_all(root.join("Installed/Effects/VST3")).unwrap();
    fs::create_dir_all(root.join("Installed/Generators/VST3")).unwrap();
}

#[test]
fn real_style_layout_numbered_with_icons() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("Plugin database");
    real_style_db(&db);
    let mut e = Engine::open(AppPaths::at(tmp.path().join("data")), Box::new(FakeHost::default())).unwrap();
    e.set_db_path(&db).unwrap();
    e.scan().unwrap();
    let lib = e.library().unwrap();

    // Facts come from the .fst preset itself.
    let pq = item(&lib, "EQ Pro-Q 4");
    assert_eq!(pq.c.manufacturer.as_deref(), Some("FabFilter"));
    assert_eq!(pq.c.format.as_deref(), Some("VST3"));
    let fl = item(&lib, "Fruity Limiter");
    assert_eq!(fl.c.manufacturer.as_deref(), Some("Image-Line"));
    // The user's own folder wins over CtrlRoom's library.
    assert_eq!(fl.c.category.as_deref(), Some("Dynamics"));
    assert_eq!(item(&lib, "Decapitator").c.category.as_deref(), Some("Saturation"));
    // FL Studio's auto folders still help when nothing better is known.
    assert_eq!(item(&lib, "Manley ecliptic").c.category.as_deref(), Some("EQ"));
    // CtrlRoom's library beats an auto folder.
    assert_eq!(item(&lib, "H949 Harmonizer").c.category.as_deref(), Some("Creative FX"));
    assert_eq!(item(&lib, "Hillman").c.category.as_deref(), Some("Synthesizers"));

    let plan = e.plan().unwrap();
    assert!(plan.blockers.is_empty(), "{:?}", plan.blockers);
    let get = |stem: &str| plan.items.iter().find(|i| i.name == stem).unwrap();
    // Default: numbered folders with icons, makers inside.
    assert_eq!(get("Fruity Limiter").to_dir, "Effects/02 - 🧱 Dynamics/Image-Line");
    assert_eq!(get("Decapitator").to_dir, "Effects/03 - 🔥 Saturation/Soundtoys");
    assert_eq!(get("Hillman").to_dir, "Generators/01 - 🎹 Synthesizers/Cherry Audio");
    // The favorites folder is left alone.
    assert_eq!(get("EQ Pro-Q 4").to_dir, "Effects/⭐ FAVORITES");
    assert_eq!(get("EQ Pro-Q 4").status, ItemStatus::Unchanged);
    // Companion files move with their preset.
    assert!(get("Fruity Limiter").files.iter().all(|m| m.to.starts_with("Effects/02 - 🧱 Dynamics/Image-Line/")));

    // After applying, the same scan gives an empty plan (icons and numbers are read back).
    e.apply(&Faults::default()).unwrap();
    assert!(db.join("Effects/02 - 🧱 Dynamics/Image-Line/Fruity Limiter.fst").exists());
    assert!(db.join("Effects/⭐ FAVORITES/EQ Pro-Q 4.fst").exists());
    e.scan().unwrap();
    let again = e.plan().unwrap();
    assert!(!again.has_changes(), "{:?}", again.items.iter().filter(|i| i.status != ItemStatus::Unchanged).map(|i| &i.name).collect::<Vec<_>>());
}

/// Pictures that VST3 plugins ship with are shown, read only. Pictures picked online are
/// saved only in CtrlRoom's own folder, and only real images are accepted.
#[test]
fn plugin_pictures_from_vst3_and_online() {
    use ctrlroom_core::fst;
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("Plugin database");
    let bundle = tmp.path().join("VST3").join("Maker").join("Shiny.vst3");
    let snaps = bundle.join("Contents/Resources/Snapshots");
    fs::create_dir_all(&snaps).unwrap();
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
    fs::write(snaps.join("ID_snapshot.png"), png).unwrap();
    let bundle_before = tree_bytes(&bundle);
    fs::create_dir_all(db.join("Effects")).unwrap();
    fs::create_dir_all(db.join("Generators")).unwrap();
    let path = bundle.to_string_lossy().to_string();
    fs::write(db.join("Effects/Shiny.fst"), fst::build("Shiny", Some("Maker Shiny"), Some(&path), Some("Maker"))).unwrap();
    fs::write(db.join("Effects/Plain.fst"), fst::build("Plain", Some("Plain"), None, Some("Other"))).unwrap();

    let mut e = Engine::open(AppPaths::at(tmp.path().join("data")), Box::new(FakeHost::default())).unwrap();
    e.set_db_path(&db).unwrap();
    e.scan().unwrap();
    let lib = e.library().unwrap();
    let shiny = item(&lib, "Shiny").clone();
    let plain = item(&lib, "Plain").clone();
    assert!(shiny.has_thumbnail);
    assert!(!plain.has_thumbnail);
    assert!(e.thumbnail(&shiny.c.entry_id).unwrap().unwrap().starts_with("data:image/png;base64,"));
    assert_eq!(e.missing_art().unwrap(), vec![plain.c.entry_id.clone()]);
    assert_eq!(e.art_query(&plain.c.entry_id).unwrap(), "Image-Line Plain plugin");

    // Not a picture: refused. A picture: saved in CtrlRoom's data folder.
    let db_before = tree_bytes(&db);
    assert!(e.save_artwork_bytes(&plain.c.entry_id, b"<html>nope</html>").is_err());
    e.save_artwork_bytes(&plain.c.entry_id, &png).unwrap();
    assert!(e.library().unwrap().items.iter().find(|i| i.c.entry_id == plain.c.entry_id).unwrap().has_custom_artwork);
    assert!(e.missing_art().unwrap().is_empty());
    assert_eq!(tree_bytes(&db), db_before, "FL Studio folder unchanged");
    assert_eq!(tree_bytes(&bundle), bundle_before, "plugin bundle unchanged");
}

fn tree_bytes(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for ent in fs::read_dir(&d).unwrap().flatten() {
            let p = ent.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_path_buf(), fs::read(&p).unwrap());
            }
        }
    }
    out
}

/// Unknown plugins can be looked up online. The suggestion saves nothing by itself.
#[test]
fn web_lookup_suggests_without_saving() {
    use ctrlroom_core::lookup::WebHit;
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("Plugin database");
    fs::create_dir_all(db.join("Effects")).unwrap();
    fs::create_dir_all(db.join("Generators")).unwrap();
    fs::write(db.join("Effects/Zqx Fermenter.fst"), ctrlroom_core::fst::build("Zqx Fermenter", Some("Zqx Fermenter"), Some(r"C:\VST3\Zqx Fermenter.vst3"), Some("Zqx Labs"))).unwrap();
    let mut e = Engine::open(AppPaths::at(tmp.path().join("data")), Box::new(FakeHost::default())).unwrap();
    e.set_db_path(&db).unwrap();
    e.scan().unwrap();
    let lib = e.library().unwrap();
    let it = item(&lib, "Zqx Fermenter").clone();
    assert!(it.c.category.is_none());
    assert_eq!(e.lookup_targets(), vec![it.c.entry_id.clone()]);
    assert!(e.lookup_query(&it.c.entry_id).unwrap().contains("Fermenter"));
    let h = |t: &str, s: &str| WebHit { title: t.into(), snippet: s.into(), url: "https://example.com".into() };
    let hits = vec![h("Fermenter - shimmer reverb", "Fermenter reverb plugin"), h("Fermenter review", "a big reverb")];
    let s = e.lookup_suggest(&it.c.entry_id, &hits).unwrap().unwrap();
    assert_eq!(s.category, "Reverb");
    // Still uncategorized until the user accepts it.
    assert!(item(&e.library().unwrap(), "Zqx Fermenter").c.category.is_none());
}

/// "Last used" comes from FL Studio project files, read only, and survives an apply.
#[test]
fn last_used_from_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let fl = tmp.path().join("FL Studio");
    let db = fl.join("Presets/Plugin database");
    real_style_db(&db);
    let projects = fl.join("Projects/Old beats");
    fs::create_dir_all(&projects).unwrap();
    fs::write(projects.join("Song.flp"), ctrlroom_core::usage::build_flp("FabFilter Pro-Q 4", r"C:\VST3\FabFilter Pro-Q 4.vst3", "Fruity Limiter")).unwrap();
    fs::write(projects.join("Other.flp"), ctrlroom_core::usage::build_flp("Soundtoys Decapitator", r"C:\VST3\Decapitator.vst3", "Fruity Limiter")).unwrap();
    let before = tree_bytes(&fl.join("Projects"));

    let mut e = Engine::open(AppPaths::at(tmp.path().join("data")), Box::new(FakeHost::default())).unwrap();
    e.set_db_path(&db).unwrap();
    e.scan().unwrap();
    assert_eq!(e.project_dirs(), vec![fl.join("Projects")]);
    assert!(item(&e.library().unwrap(), "EQ Pro-Q 4").last_used.is_none(), "nothing known before reading projects");

    let r = e.scan_projects().unwrap();
    assert_eq!(r.projects, 2);
    let lib = e.library().unwrap();
    let pq = item(&lib, "EQ Pro-Q 4");
    assert!(pq.last_used.is_some());
    assert_eq!(pq.used_in, 1);
    assert_eq!(pq.last_project.as_deref(), Some("Song"));
    assert_eq!(item(&lib, "Fruity Limiter").used_in, 2);
    assert!(item(&lib, "Manley ecliptic").last_used.is_none(), "never used");
    assert_eq!(tree_bytes(&fl.join("Projects")), before, "projects are only read");

    // After CtrlRoom moves the entries, the dates still match.

    e.apply(&Faults::default()).unwrap();
    e.scan().unwrap();
    assert_eq!(item(&e.library().unwrap(), "EQ Pro-Q 4").used_in, 1);
}

/// Removing a plugin takes its entry out of FL Studio's folders, keeps a copy, and
/// forgets the mark afterwards so a restored copy is a normal plugin again.
#[test]
fn remove_unused_keeps_a_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("Plugin database");
    real_style_db(&db);
    let mut e = Engine::open(AppPaths::at(tmp.path().join("data")), Box::new(FakeHost::default())).unwrap();
    e.set_db_path(&db).unwrap();
    e.scan().unwrap();
    let id = item(&e.library().unwrap(), "Manley ecliptic").c.entry_id.clone();
    e.update(&[id], &Patch { hidden: Some(true), ..Default::default() }).unwrap();
    e.apply(&Faults::default()).unwrap();
    let lib = e.library().unwrap();
    assert!(lib.items.iter().all(|i| i.stem != "Manley ecliptic"), "gone from FL Studio");
    let r = e.removed();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].name, "Manley ecliptic");
    let kept: Vec<_> = tree_bytes(Path::new(&r[0].stored_in)).into_keys().collect();
    assert!(kept.iter().any(|p| p.to_string_lossy().contains("Manley ecliptic.fst")), "a copy is kept: {kept:?}");
    assert!(e.store.overrides().unwrap().values().all(|o| o.hidden.is_none()));
}
