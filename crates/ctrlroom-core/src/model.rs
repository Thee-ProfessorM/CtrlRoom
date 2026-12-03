//! Shared data types used across the engine and sent to the user interface.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which top level FL Studio folder an entry lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Effect,
    Generator,
}

impl Kind {
    /// The folder name FL Studio uses for this kind inside the Plugin database.
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Effect => "Effects",
            Kind::Generator => "Generators",
        }
    }
    pub fn all() -> [Kind; 2] {
        [Kind::Effect, Kind::Generator]
    }
    pub fn key(self) -> &'static str {
        match self {
            Kind::Effect => "effect",
            Kind::Generator => "generator",
        }
    }
}

/// One file on disk, relative to the Plugin database root, always with `/` separators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRecord {
    pub rel_path: String,
    pub size: u64,
    pub sha256: String,
    pub readonly: bool,
}

/// A logical plugin database entry: every file that shares a base name in one folder
/// (for example `Pro-Q 4.fst`, `Pro-Q 4.nfo` and `Pro-Q 4.png`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// Stable id: `<kind>:<lowercase file stem>` plus `#n` when the same stem appears twice.
    pub id: String,
    pub kind: Kind,
    /// File name without extension. This is the name FL Studio shows.
    pub stem: String,
    /// Folder that holds the entry, relative to the database root (e.g. `Effects/Reverb`).
    pub rel_dir: String,
    pub files: Vec<FileRecord>,
    pub has_preset: bool,
    pub thumbnail: Option<String>,
    /// Key/value fields read from the entry's `.nfo` file, if any.
    pub nfo: BTreeMap<String, String>,
    /// File extensions in the group that CtrlRoom does not recognise (kept with the entry).
    pub unknown_extensions: Vec<String>,
    pub total_size: u64,
    /// Facts read from the `.fst` preset (plugin name, maker, plugin file type).
    #[serde(default)]
    pub fst: Option<crate::fst::FstInfo>,
}

/// A plugin as listed in FL Studio's read-only `Installed` inventory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPlugin {
    pub name: String,
    pub vendor: Option<String>,
    pub kind: Option<Kind>,
    /// Format folder FL Studio filed it under (VST, VST3, CLAP, Fruity, AU, ...).
    pub format: Option<String>,
    pub rel_path: String,
    pub nfo: BTreeMap<String, String>,
}

/// Files inside Effects or Generators that are not plugin entries (for example
/// `desktop.ini`). They are kept exactly where they are.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LooseFile {
    pub file: FileRecord,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Problem {
    pub path: String,
    pub message: String,
    /// When true, CtrlRoom refuses to apply changes until it is resolved.
    pub blocking: bool,
}

/// The full result of reading a Plugin database folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Inventory {
    pub root: String,
    pub entries: Vec<Entry>,
    pub installed: Vec<InstalledPlugin>,
    pub loose_files: Vec<LooseFile>,
    pub problems: Vec<Problem>,
    /// Hash over every file in `Installed`, used to prove it was never changed.
    pub installed_fingerprint: String,
    pub installed_file_count: usize,
    pub scanned_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    UserOverride,
    UserPrefix,
    BundledRule,
    InstalledMetadata,
    EntryMetadata,
    ExistingFolder,
    Keyword,
    Unknown,
}

/// What CtrlRoom believes about one entry, with where each fact came from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Classification {
    pub entry_id: String,
    pub kind: Kind,
    /// Name with any user category prefix (like `COMP `) removed.
    pub display_name: String,
    pub plugin_key: String,
    pub prefix: Option<String>,
    pub manufacturer: Option<String>,
    pub manufacturer_source: Source,
    pub category: Option<String>,
    pub subcategory: Option<String>,
    pub category_source: Source,
    pub confidence: f32,
    pub tags: Vec<String>,
    pub format: Option<String>,
    pub reasons: Vec<String>,
    pub favorite: bool,
    pub notes: String,
    pub custom_folder: Option<String>,
    pub hidden: bool,
    pub overridden: bool,
}

/// A user's correction for one entry. Every field is optional; `None` means "use automatic".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Override {
    pub manufacturer: Option<String>,
    pub category: Option<String>,
    pub subcategory: Option<String>,
    pub tags: Option<Vec<String>>,
    pub notes: Option<String>,
    pub favorite: Option<bool>,
    pub custom_folder: Option<String>,
    pub hidden: Option<bool>,
}
