//! Find FL Studio's Plugin database folder. The default is
//! `Documents\Image-Line\FL Studio\Presets\Plugin database`, but Documents may be
//! redirected (OneDrive) and FL Studio lets users move its user data folder, so we look
//! in several places and always allow a manual choice.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidate {
    pub path: String,
    pub source: String,
    pub has_effects: bool,
    pub has_generators: bool,
    pub has_installed: bool,
    pub looks_valid: bool,
}

#[derive(Debug, Clone, Default)]
pub struct DetectEnv {
    /// The real Documents folder (Windows known folder, follows OneDrive redirection).
    pub documents: Option<PathBuf>,
    pub user_profile: Option<PathBuf>,
    pub onedrive: Vec<PathBuf>,
    /// Folders found in FL Studio's registry settings.
    pub registry: Vec<PathBuf>,
    pub program_files: Vec<PathBuf>,
}

impl DetectEnv {
    pub fn system() -> DetectEnv {
        let mut onedrive = Vec::new();
        for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Some(v) = std::env::var_os(var) {
                onedrive.push(PathBuf::from(v));
            }
        }
        let mut program_files = Vec::new();
        for var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(v) = std::env::var_os(var) {
                program_files.push(PathBuf::from(v));
            }
        }
        DetectEnv {
            documents: dirs::document_dir(),
            user_profile: dirs::home_dir(),
            onedrive,
            registry: registry_paths(),
            program_files,
        }
    }
}

#[cfg(windows)]
fn registry_paths() -> Vec<PathBuf> {
    use winreg::enums::*;
    use winreg::RegKey;
    let mut out = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for key in ["Software\\Image-Line\\Shared\\Paths", "Software\\Image-Line\\FL Studio", "Software\\Image-Line\\Shared"] {
        if let Ok(k) = hkcu.open_subkey(key) {
            for (_, value) in k.enum_values().flatten() {
                let s = value.to_string().trim_matches('"').trim().to_string();
                if s.len() > 3 && (s.contains(":\\") || s.starts_with("\\\\")) {
                    out.push(PathBuf::from(s));
                }
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn registry_paths() -> Vec<PathBuf> {
    Vec::new()
}

pub fn describe(path: &Path, source: &str) -> Candidate {
    let has_effects = path.join("Effects").is_dir();
    let has_generators = path.join("Generators").is_dir();
    let has_installed = path.join("Installed").is_dir();
    Candidate {
        path: path.to_string_lossy().into_owned(),
        source: source.to_string(),
        has_effects,
        has_generators,
        has_installed,
        looks_valid: path.is_dir() && (has_installed || has_effects || has_generators),
    }
}

/// All likely locations, best first. Only folders that exist are returned.
pub fn candidates(env: &DetectEnv) -> Vec<Candidate> {
    let tail = ["Image-Line", "FL Studio", "Presets", "Plugin database"];
    let join = |base: &Path, parts: &[&str]| parts.iter().fold(base.to_path_buf(), |p, s| p.join(s));
    let mut list: Vec<(PathBuf, String)> = Vec::new();
    if let Some(d) = &env.documents {
        list.push((join(d, &tail), "Documents folder".into()));
    }
    if let Some(h) = &env.user_profile {
        list.push((join(&h.join("Documents"), &tail), "User profile Documents".into()));
        list.push((join(&h.join("OneDrive").join("Documents"), &tail), "OneDrive Documents".into()));
    }
    for o in &env.onedrive {
        list.push((join(&o.join("Documents"), &tail), "OneDrive Documents".into()));
    }
    for r in &env.registry {
        list.push((r.clone(), "FL Studio settings".into()));
        list.push((join(r, &["Presets", "Plugin database"]), "FL Studio settings".into()));
        list.push((join(r, &["FL Studio", "Presets", "Plugin database"]), "FL Studio settings".into()));
        list.push((join(r, &["Data", "Patches", "Plugin database"]), "FL Studio settings".into()));
    }
    for pf in &env.program_files {
        let il = pf.join("Image-Line");
        if let Ok(rd) = std::fs::read_dir(&il) {
            for e in rd.flatten() {
                list.push((join(&e.path(), &["Data", "Patches", "Plugin database"]), "FL Studio program folder (older versions)".into()));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (p, src) in list {
        let key = p.to_string_lossy().to_lowercase();
        if !seen.insert(key) || !p.is_dir() {
            continue;
        }
        let c = describe(&p, &src);
        if c.looks_valid {
            out.push(c);
        }
    }
    out
}

pub fn best(env: &DetectEnv) -> Option<Candidate> {
    candidates(env).into_iter().next()
}

/// Accept a folder the user picked. They may pick the database itself, or a parent such
/// as `Image-Line` or `FL Studio`; we walk down to the database when we can.
pub fn resolve_user_choice(path: &Path) -> Option<Candidate> {
    let options = [
        path.to_path_buf(),
        path.join("Plugin database"),
        path.join("Presets").join("Plugin database"),
        path.join("FL Studio").join("Presets").join("Plugin database"),
        path.join("Image-Line").join("FL Studio").join("Presets").join("Plugin database"),
    ];
    options.iter().map(|p| describe(p, "Chosen by you")).find(|c| c.looks_valid)
}
