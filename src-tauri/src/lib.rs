//! Tauri shell: exposes the CtrlRoom engine to the interface as commands.

use ctrlroom_core::engine::{AppSettings, Library, Patch, Status};
use ctrlroom_core::env::{AppPaths, RealHost};
use ctrlroom_core::plan::{LayoutSettings, Plan};
use ctrlroom_core::txn::{Faults, Journal, TxnReport};
use ctrlroom_core::daw::Daw;
use ctrlroom_core::{backup::BackupSummary, detect::Candidate, duplicates::DuplicateGroup, store::Collection, Engine};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::State;

type Shared = Arc<Mutex<Engine>>;
type R<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

/// Run blocking engine work off the interface thread.
async fn with<T: Send + 'static>(state: &Shared, f: impl FnOnce(&mut Engine) -> anyhow::Result<T> + Send + 'static) -> R<T> {
    let s = state.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut g = s.lock().map_err(|_| "CtrlRoom is busy. Please try again.".to_string())?;
        f(&mut g).map_err(err)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn log_line(e: &Engine, msg: &str) {
    let path = e.paths.logs().join("ctrlroom.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {msg}", ctrlroom_core::util::now_iso());
    }
}

/// File in CtrlRoom's base data folder that remembers which program was open last.
fn daw_file(base: &AppPaths) -> PathBuf {
    base.data_dir.join("current-program.txt")
}

fn open_engine(base: &AppPaths, daw: Daw) -> anyhow::Result<Engine> {
    Engine::open_for(Engine::paths_for(base, daw), Box::new(RealHost), daw)
}

/// Switch CtrlRoom to another music program. Each program keeps its own data.
#[tauri::command]
async fn set_daw(state: State<'_, Shared>, daw: String) -> R<Status> {
    let d = Daw::from_key(&daw).ok_or_else(|| format!("Unknown program {daw}"))?;
    with(&state, move |e| {
        if e.daw != d {
            let base = AppPaths::default_location()?;
            *e = open_engine(&base, d)?;
            std::fs::write(daw_file(&base), d.key())?;
            log_line(e, &format!("switched to {}", d.label()));
        }
        Ok(e.status())
    })
    .await
}

#[tauri::command]
async fn status(state: State<'_, Shared>) -> R<Status> {
    with(&state, |e| Ok(e.status())).await
}

#[tauri::command]
async fn settings(state: State<'_, Shared>) -> R<AppSettings> {
    with(&state, |e| Ok(e.settings())).await
}

#[tauri::command]
async fn detect(state: State<'_, Shared>) -> R<Vec<Candidate>> {
    with(&state, |e| Ok(e.detect())).await
}

#[tauri::command]
async fn set_db_path(state: State<'_, Shared>, path: String) -> R<Candidate> {
    with(&state, move |e| e.set_db_path(&PathBuf::from(path))).await
}

#[tauri::command]
async fn set_backups_dir(state: State<'_, Shared>, path: String) -> R<()> {
    with(&state, move |e| e.set_backups_dir(&PathBuf::from(path))).await
}

#[tauri::command]
async fn set_view(state: State<'_, Shared>, view: String) -> R<()> {
    with(&state, move |e| e.set_view(&view)).await
}

#[tauri::command]
async fn scan(state: State<'_, Shared>) -> R<Library> {
    with(&state, |e| {
        let lib = e.scan()?;
        log_line(e, &format!("Scanned {} entries ({} new)", lib.items.len(), lib.diff.new_entries.len()));
        Ok(lib)
    })
    .await
}

#[tauri::command]
async fn library(state: State<'_, Shared>) -> R<Library> {
    with(&state, |e| e.library()).await
}

#[tauri::command]
async fn update_entries(state: State<'_, Shared>, ids: Vec<String>, patch: Patch) -> R<Library> {
    with(&state, move |e| e.update(&ids, &patch)).await
}

#[tauri::command]
async fn reset_entries(state: State<'_, Shared>, ids: Vec<String>) -> R<Library> {
    with(&state, move |e| e.reset(&ids)).await
}

#[tauri::command]
async fn mark_reviewed(state: State<'_, Shared>, ids: Vec<String>) -> R<Library> {
    with(&state, move |e| e.mark_reviewed(&ids)).await
}

#[tauri::command]
async fn get_plan(state: State<'_, Shared>) -> R<Plan> {
    with(&state, |e| e.plan()).await
}

#[tauri::command]
async fn set_layout(state: State<'_, Shared>, layout: LayoutSettings) -> R<Library> {
    with(&state, move |e| {
        e.set_layout(layout)?;
        e.library()
    })
    .await
}

#[tauri::command]
async fn apply_plan(state: State<'_, Shared>) -> R<TxnReport> {
    with(&state, |e| {
        let r = e.apply(&Faults::default());
        match &r {
            Ok(r) => log_line(e, &format!("Organized: {} entries moved, backup {:?}", r.entries_moved, r.backup_id)),
            Err(x) => log_line(e, &format!("Organize failed: {x:#}")),
        }
        r
    })
    .await
}

#[tauri::command]
async fn backups(state: State<'_, Shared>) -> R<Vec<BackupSummary>> {
    with(&state, |e| e.backups()).await
}

#[tauri::command]
async fn create_backup(state: State<'_, Shared>) -> R<BackupSummary> {
    with(&state, |e| e.create_backup()).await
}

#[tauri::command]
async fn verify_backup(state: State<'_, Shared>, id: String) -> R<bool> {
    with(&state, move |e| e.verify_backup(&id)).await
}

#[tauri::command]
async fn restore_backup(state: State<'_, Shared>, id: String) -> R<TxnReport> {
    with(&state, move |e| {
        let r = e.restore(&id, &Faults::default());
        log_line(e, &format!("Restore {id}: {}", if r.is_ok() { "ok".to_string() } else { format!("{:#}", r.as_ref().err().unwrap()) }));
        r
    })
    .await
}

#[tauri::command]
async fn undo_last(state: State<'_, Shared>) -> R<TxnReport> {
    with(&state, |e| {
        let r = e.undo(&Faults::default());
        log_line(e, &format!("Undo: {}", if r.is_ok() { "ok".to_string() } else { format!("{:#}", r.as_ref().err().unwrap()) }));
        r
    })
    .await
}

#[tauri::command]
async fn delete_backup(state: State<'_, Shared>, id: String) -> R<()> {
    with(&state, move |e| {
        log_line(e, &format!("Deleted backup {id} at the user's request"));
        e.delete_backup(&id)
    })
    .await
}

#[tauri::command]
async fn recover(state: State<'_, Shared>) -> R<Vec<String>> {
    with(&state, |e| e.recover()).await
}

#[tauri::command]
async fn history(state: State<'_, Shared>) -> R<Vec<Journal>> {
    with(&state, |e| e.history()).await
}

#[tauri::command]
async fn duplicates(state: State<'_, Shared>) -> R<Vec<DuplicateGroup>> {
    with(&state, |e| e.duplicates()).await
}

#[tauri::command]
async fn thumbnail(state: State<'_, Shared>, id: String) -> R<Option<String>> {
    with(&state, move |e| e.thumbnail(&id)).await
}

#[tauri::command]
async fn set_artwork(state: State<'_, Shared>, id: String, path: Option<String>) -> R<()> {
    with(&state, move |e| e.set_custom_artwork(&id, path.as_deref().map(std::path::Path::new))).await
}

// Online pictures. Only runs when the user asks. Sends the search words, nothing else.
fn http_get(url: &str, limit: usize) -> anyhow::Result<Vec<u8>> {
    use std::io::Read;
    if !ctrlroom_core::art::is_http(url) {
        anyhow::bail!("Not a web link.");
    }
    let resp = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36")
        .build()
        .get(url)
        .set("Accept-Language", "en-US,en;q=0.9")
        .call()
        .map_err(|e| anyhow::anyhow!("Could not reach the website ({e})."))?;
    let mut buf = Vec::new();
    resp.into_reader().take(limit as u64 + 1).read_to_end(&mut buf)?;
    if buf.len() > limit {
        anyhow::bail!("That picture is too big.");
    }
    Ok(buf)
}

#[derive(serde::Serialize)]
struct ArtSearch {
    query: String,
    candidates: Vec<ctrlroom_core::art::Candidate>,
}

#[tauri::command]
async fn art_search(state: State<'_, Shared>, id: String, query: Option<String>) -> R<ArtSearch> {
    let query = match query.map(|q| q.trim().to_string()).filter(|q| !q.is_empty()) {
        Some(q) => q,
        None => with(&state, move |e| e.art_query(&id)).await?,
    };
    let q = query.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let html = http_get(&ctrlroom_core::art::bing_images_url(&q), 8 * 1024 * 1024)?;
        Ok::<_, anyhow::Error>(ctrlroom_core::art::parse_bing_images(&String::from_utf8_lossy(&html), 12))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err)
    .map(|candidates| ArtSearch { query, candidates })
}

/// Fetch a picture for showing only (nothing is saved).
#[tauri::command]
async fn art_preview(url: String) -> R<String> {
    use base64::Engine as _;
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = http_get(&url, ctrlroom_core::art::MAX_IMAGE_BYTES)?;
        let ext = ctrlroom_core::art::image_ext(&bytes).ok_or_else(|| anyhow::anyhow!("Not a picture."))?;
        let mime = if ext == "jpg" { "jpeg".to_string() } else { ext.to_string() };
        Ok::<_, anyhow::Error>(format!("data:image/{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err)
}

/// Save the picture the user picked. Tries the full size picture, then the preview.
#[tauri::command]
async fn art_accept(state: State<'_, Shared>, id: String, urls: Vec<String>) -> R<()> {
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        let mut last = anyhow::anyhow!("No picture link.");
        for u in urls {
            match http_get(&u, ctrlroom_core::art::MAX_IMAGE_BYTES) {
                Ok(b) if ctrlroom_core::art::image_ext(&b).is_some() => return Ok(b),
                Ok(_) => last = anyhow::anyhow!("That link is not a picture CtrlRoom can use."),
                Err(e) => last = e,
            }
        }
        Err(last)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err)?;
    with(&state, move |e| e.save_artwork_bytes(&id, &bytes)).await
}

#[derive(serde::Serialize)]
struct Lookup {
    query: String,
    hits: Vec<ctrlroom_core::lookup::WebHit>,
    suggestion: Option<ctrlroom_core::lookup::Suggestion>,
}

/// Search the web for a plugin's name and suggest a category. Saves nothing.
#[tauri::command]
async fn lookup_category(state: State<'_, Shared>, id: String) -> R<Lookup> {
    let i = id.clone();
    let query = with(&state, move |e| e.lookup_query(&i)).await?;
    let q = query.clone();
    let hits = tauri::async_runtime::spawn_blocking(move || {
        let html = http_get(&ctrlroom_core::lookup::bing_web_url(&q), 8 * 1024 * 1024)?;
        Ok::<_, anyhow::Error>(ctrlroom_core::lookup::parse_bing_web(&String::from_utf8_lossy(&html), 10))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err)?;
    let h = hits.clone();
    let suggestion = with(&state, move |e| e.lookup_suggest(&id, &h)).await?;
    Ok(Lookup { query, hits, suggestion })
}

#[tauri::command]
async fn lookup_targets(state: State<'_, Shared>) -> R<Vec<String>> {
    with(&state, |e| Ok(e.lookup_targets())).await
}

/// Read FL Studio project files (read only) to learn which plugins are used and when.
#[tauri::command]
async fn scan_projects(state: State<'_, Shared>) -> R<ctrlroom_core::usage::UsageReport> {
    let dirs = with(&state, |e| Ok(e.project_dirs())).await?;
    if dirs.is_empty() {
        return Err("CtrlRoom could not find your FL Studio projects folder. Choose it in Settings.".into());
    }
    let report = tauri::async_runtime::spawn_blocking(move || ctrlroom_core::usage::build_report(&dirs)).await.map_err(|e| e.to_string())?;
    let r = report.clone();
    with(&state, move |e| e.save_usage(&r)).await?;
    Ok(report)
}

#[derive(serde::Serialize)]
struct UsageInfo {
    folders: Vec<String>,
    scanned_at: Option<String>,
    projects: usize,
    unreadable: usize,
}

#[tauri::command]
async fn usage_info(state: State<'_, Shared>) -> R<UsageInfo> {
    with(&state, |e| {
        let u = e.usage();
        Ok(UsageInfo {
            folders: e.project_dirs().iter().map(|d| d.to_string_lossy().to_string()).collect(),
            scanned_at: u.as_ref().map(|u| u.scanned_at.clone()),
            projects: u.as_ref().map(|u| u.projects).unwrap_or(0),
            unreadable: u.as_ref().map(|u| u.unreadable).unwrap_or(0),
        })
    })
    .await
}

#[tauri::command]
async fn removed(state: State<'_, Shared>) -> R<Vec<ctrlroom_core::engine::Removed>> {
    with(&state, |e| Ok(e.removed())).await
}

#[tauri::command]
async fn set_project_dirs(state: State<'_, Shared>, dirs: Vec<String>) -> R<()> {
    with(&state, move |e| e.set_project_dirs(dirs)).await
}

#[tauri::command]
async fn missing_art(state: State<'_, Shared>) -> R<Vec<String>> {
    with(&state, |e| e.missing_art()).await
}

#[tauri::command]
async fn categories(state: State<'_, Shared>) -> R<serde_json::Value> {
    with(&state, |e| Ok(serde_json::to_value(e.rules_categories())?)).await
}

#[tauri::command]
async fn collections(state: State<'_, Shared>) -> R<Vec<Collection>> {
    with(&state, |e| e.collections()).await
}

#[tauri::command]
async fn create_collection(state: State<'_, Shared>, name: String, ids: Vec<String>) -> R<Vec<Collection>> {
    with(&state, move |e| {
        let id = e.store.create_collection(&name)?;
        e.store.set_collection_members(id, &ids, &[])?;
        e.collections()
    })
    .await
}

#[tauri::command]
async fn rename_collection(state: State<'_, Shared>, id: i64, name: String) -> R<Vec<Collection>> {
    with(&state, move |e| {
        e.store.rename_collection(id, &name)?;
        e.collections()
    })
    .await
}

#[tauri::command]
async fn delete_collection(state: State<'_, Shared>, id: i64) -> R<Vec<Collection>> {
    with(&state, move |e| {
        e.store.delete_collection(id)?;
        e.collections()
    })
    .await
}

#[tauri::command]
async fn set_collection_members(state: State<'_, Shared>, id: i64, add: Vec<String>, remove: Vec<String>) -> R<Vec<Collection>> {
    with(&state, move |e| {
        e.store.set_collection_members(id, &add, &remove)?;
        e.collections()
    })
    .await
}

#[tauri::command]
async fn profiles(state: State<'_, Shared>) -> R<Vec<(String, LayoutSettings)>> {
    with(&state, |e| e.store.profiles()).await
}

#[tauri::command]
async fn save_profile(state: State<'_, Shared>, name: String, layout: LayoutSettings) -> R<()> {
    with(&state, move |e| e.store.save_profile(&name, &layout)).await
}

#[tauri::command]
async fn delete_profile(state: State<'_, Shared>, name: String) -> R<()> {
    with(&state, move |e| e.store.delete_profile(&name)).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = AppPaths::default_location().expect("local app data folder");
    let daw = std::fs::read_to_string(daw_file(&paths)).ok().and_then(|k| Daw::from_key(k.trim())).unwrap_or_default();
    let engine = open_engine(&paths, daw).or_else(|_| open_engine(&paths, Daw::FlStudio)).expect("open CtrlRoom data");
    let shared: Shared = Arc::new(Mutex::new(engine));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            set_daw,
            status,
            settings,
            detect,
            set_db_path,
            set_backups_dir,
            set_view,
            scan,
            library,
            update_entries,
            reset_entries,
            mark_reviewed,
            get_plan,
            set_layout,
            apply_plan,
            backups,
            create_backup,
            verify_backup,
            restore_backup,
            undo_last,
            delete_backup,
            recover,
            history,
            duplicates,
            thumbnail,
            set_artwork,
            art_search,
            art_preview,
            art_accept,
            missing_art,
            scan_projects,
            usage_info,
            set_project_dirs,
            removed,
            lookup_category,
            lookup_targets,
            categories,
            collections,
            create_collection,
            rename_collection,
            delete_collection,
            set_collection_members,
            profiles,
            save_profile,
            delete_profile
        ])
        .run(tauri::generate_context!())
        .expect("error while running CtrlRoom");
}
