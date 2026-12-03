//! Phase B and C: work out where every entry should go, check it is safe, and describe
//! the result for the preview. Nothing here touches the disk.

use crate::classify::Rules;
use crate::inventory::split_name;
use crate::model::*;
use crate::util::sanitize_segment;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Category,
    Manufacturer,
    Hybrid,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderDef {
    pub name: String,
    pub number: u32,
}

/// How the folders should look. Saved in the CtrlRoom settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutSettings {
    pub mode: Mode,
    /// Put "01 - " style numbers in front of category folders.
    pub numbered: bool,
    pub effect_categories: Vec<FolderDef>,
    pub generator_categories: Vec<FolderDef>,
    pub uncategorized: FolderDef,
    pub unknown_manufacturer: String,
    /// Remove name prefixes like "COMP " once the entry sits in a category folder.
    pub strip_prefixes: bool,
    /// Add a sub folder per subcategory (for example Dynamics/FET).
    pub subcategory_folders: bool,
    /// Create folders for categories that have no entries.
    pub include_empty: bool,
    /// Custom mode: category name -> folder path (use "/" for nesting).
    pub custom_paths: BTreeMap<String, String>,
    /// Put an icon in category folder names, for example "01 - 🎛️ EQ".
    #[serde(default = "yes")]
    pub icons: bool,
    /// Top level folders CtrlRoom leaves exactly as they are (matched without icons or numbers).
    #[serde(default = "default_keep")]
    pub keep_folders: Vec<String>,
}

fn yes() -> bool {
    true
}

fn default_keep() -> Vec<String> {
    vec!["FAVORITES".into()]
}

/// Icon shown in front of a category folder name. Unknown (custom) categories get none.
pub fn icon_for(category: &str) -> Option<&'static str> {
    Some(match category {
        "EQ" => "🎛️",
        "Dynamics" => "🧱",
        "Saturation" => "🔥",
        "Reverb" => "🌊",
        "Delay" => "⏱️",
        "Modulation" => "🌀",
        "Pitch Correction" => "🎵",
        "Stereo Imaging" => "🔊",
        "Mastering" => "💿",
        "Creative FX" => "✨",
        "Restoration" => "🩹",
        "Metering" => "📊",
        "Utility" => "🧠",
        "Vocal Processing" => "🎤",
        "Channel Strips" => "🎚️",
        "Synthesizers" => "🎹",
        "Samplers" => "🎼",
        "Keys and Pianos" => "🎶",
        "Drums and Percussion" => "🥁",
        "Bass" => "🔉",
        "Guitars" => "🎸",
        "Orchestral" => "🎻",
        "Modular" => "🔌",
        "Romplers" => "💽",
        "Instrument Suites" => "🧰",
        "Uncategorized" => "❓",
        _ => return None,
    })
}

impl LayoutSettings {
    pub fn from_rules(rules: &Rules) -> Self {
        let f = |v: &[crate::classify::CategoryDef]| v.iter().map(|c| FolderDef { name: c.name.clone(), number: c.number }).collect();
        LayoutSettings {
            mode: Mode::Hybrid,
            numbered: true,
            effect_categories: f(&rules.categories.effect_categories),
            generator_categories: f(&rules.categories.generator_categories),
            uncategorized: FolderDef { name: rules.categories.uncategorized.name.clone(), number: rules.categories.uncategorized.number },
            unknown_manufacturer: "Unknown Manufacturer".into(),
            strip_prefixes: false,
            subcategory_folders: false,
            include_empty: false,
            custom_paths: BTreeMap::new(),
            icons: true,
            keep_folders: default_keep(),
        }
    }

    fn defs(&self, kind: Kind) -> &[FolderDef] {
        match kind {
            Kind::Effect => &self.effect_categories,
            Kind::Generator => &self.generator_categories,
        }
    }

    fn label(&self, def: &FolderDef) -> String {
        let name = match icon_for(&def.name).filter(|_| self.icons) {
            Some(i) => format!("{i} {}", def.name),
            None => def.name.clone(),
        };
        if self.numbered {
            format!("{:02} - {name}", def.number)
        } else {
            name
        }
    }

    /// Folder name for a category (numbered if that is turned on).
    pub fn category_folder(&self, kind: Kind, category: Option<&str>) -> String {
        match category.and_then(|c| self.defs(kind).iter().find(|d| d.name.eq_ignore_ascii_case(c))) {
            Some(def) => self.label(def),
            None => match category {
                // A category the user typed that is not in the list: use it as is.
                Some(c) if !c.trim().is_empty() => c.trim().to_string(),
                _ => self.label(&self.uncategorized),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMove {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemStatus {
    Unchanged,
    Move,
    Rename,
    Hide,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanItem {
    pub entry_id: String,
    pub kind: Kind,
    pub name: String,
    pub from_dir: String,
    /// Empty when the entry is hidden (kept only in CtrlRoom's hidden store and backups).
    pub to_dir: String,
    pub new_stem: String,
    pub files: Vec<FileMove>,
    pub status: ItemStatus,
    pub category: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TreeNode {
    pub name: String,
    pub entries: Vec<String>,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    fn insert(&mut self, path: &[&str], entry: String) {
        match path.split_first() {
            None => self.entries.push(entry),
            Some((head, rest)) => {
                let idx = match self.children.iter().position(|c| c.name == *head) {
                    Some(i) => i,
                    None => {
                        self.children.push(TreeNode { name: head.to_string(), ..Default::default() });
                        self.children.len() - 1
                    }
                };
                self.children[idx].insert(rest, entry);
            }
        }
    }
    fn sort(&mut self) {
        self.entries.sort_by_key(|a| a.to_lowercase());
        self.children.sort_by_key(|a| a.name.to_lowercase());
        for c in &mut self.children {
            c.sort();
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlanStats {
    pub total: usize,
    pub moved: usize,
    pub renamed: usize,
    pub unchanged: usize,
    pub hidden: usize,
    pub uncategorized: usize,
    pub conflicts: usize,
    pub folders_before: usize,
    pub folders_after: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub root: String,
    pub items: Vec<PlanItem>,
    /// Files that are not entries. They stay exactly where they are.
    pub kept_files: Vec<String>,
    pub empty_folders: Vec<String>,
    pub warnings: Vec<String>,
    pub blockers: Vec<String>,
    pub before: TreeNode,
    pub after: TreeNode,
    pub stats: PlanStats,
    /// Bytes that will be copied into staging (Effects + Generators).
    pub tree_bytes: u64,
}

impl Plan {
    pub fn has_changes(&self) -> bool {
        self.items.iter().any(|i| i.status != ItemStatus::Unchanged) || !self.empty_folders.is_empty()
    }
    pub fn is_blocked(&self) -> bool {
        !self.blockers.is_empty()
    }
}

/// Longest full path Windows programs without long-path support can open.
pub const MAX_PATH: usize = 259;

fn rename_file(file_rel: &str, old_stem: &str, new_stem: &str) -> String {
    let name = file_rel.rsplit('/').next().unwrap_or(file_rel);
    // Keep everything after the stem (".fst", ".nfo", ...) exactly as it was.
    let suffix = if name.len() >= old_stem.len() && name[..old_stem.len()].eq_ignore_ascii_case(old_stem) {
        name[old_stem.len()..].to_string()
    } else {
        let (_, ext) = split_name(name);
        format!(".{ext}")
    };
    format!("{new_stem}{suffix}")
}

/// Turn "Mixing/Vocal Chain" into safe segments.
fn safe_path(path: &str, warnings: &mut Vec<String>) -> Vec<String> {
    path.split(['/', '\\'])
        .filter(|s| !s.trim().is_empty() && *s != "." && *s != "..")
        .map(|s| {
            let (safe, changed) = sanitize_segment(s);
            if changed {
                warnings.push(format!("Folder name \"{s}\" was changed to \"{safe}\" so Windows accepts it."));
            }
            safe
        })
        .collect()
}

pub fn build_plan(inv: &Inventory, cls: &[Classification], layout: &LayoutSettings) -> Plan {
    let by_id: HashMap<&str, &Classification> = cls.iter().map(|c| (c.entry_id.as_str(), c)).collect();
    let mut warnings = Vec::new();
    let mut blockers: Vec<String> = inv.problems.iter().filter(|p| p.blocking).map(|p| format!("{}: {}", p.path, p.message)).collect();
    let mut warned = HashSet::new();

    // Paths that are already spoken for (lowercase, like Windows).
    let mut taken: HashSet<String> = HashSet::new();
    let mut kept_files = Vec::new();
    for l in &inv.loose_files {
        taken.insert(l.file.rel_path.to_lowercase());
        kept_files.push(l.file.rel_path.clone());
    }

    let mut items = Vec::new();
    let mut before = TreeNode { name: "Plugin database".into(), ..Default::default() };
    let mut after = TreeNode { name: "Plugin database".into(), ..Default::default() };
    let mut stats = PlanStats { total: inv.entries.len(), ..Default::default() };

    // Loose companions: a thumbnail or .nfo whose preset sits in another folder (FL Studio
    // users end up with these after moving things by hand). They follow their preset.
    let follow = companion_targets(inv);
    let mut placed: HashMap<String, (String, String)> = HashMap::new();

    // Process in a stable order so repeated runs give the same answer. Companions go last.
    let mut entries: Vec<&Entry> = inv.entries.iter().collect();
    entries.sort_by(|a, b| (follow.contains_key(&a.id), &a.id).cmp(&(follow.contains_key(&b.id), &b.id)));

    for e in entries {
        let c = by_id.get(e.id.as_str()).copied();
        before.insert(&e.rel_dir.split('/').collect::<Vec<_>>(), e.stem.clone());
        let category = c.and_then(|c| c.category.clone());
        if category.is_none() {
            stats.uncategorized += 1;
        }
        if c.is_some_and(|c| c.hidden) {
            stats.hidden += 1;
            items.push(PlanItem {
                entry_id: e.id.clone(),
                kind: e.kind,
                name: e.stem.clone(),
                from_dir: e.rel_dir.clone(),
                to_dir: String::new(),
                new_stem: e.stem.clone(),
                files: e.files.iter().map(|f| FileMove { from: f.rel_path.clone(), to: String::new() }).collect(),
                status: ItemStatus::Hide,
                category,
                note: Some("Hidden. Kept in CtrlRoom's hidden store, recoverable any time.".into()),
            });
            continue;
        }

        // Folders the user asked to keep (like ⭐ FAVORITES) stay exactly as they are.
        let top = e.rel_dir.split('/').nth(1);
        if top.is_some_and(|t| crate::classify::is_kept_folder(&layout.keep_folders, t)) {
            for f in &e.files {
                taken.insert(f.rel_path.to_lowercase());
            }
            stats.unchanged += 1;
            placed.insert(e.id.clone(), (e.rel_dir.clone(), e.stem.clone()));
            after.insert(&e.rel_dir.split('/').collect::<Vec<_>>(), e.stem.clone());
            items.push(PlanItem {
                entry_id: e.id.clone(),
                kind: e.kind,
                name: e.stem.clone(),
                from_dir: e.rel_dir.clone(),
                to_dir: e.rel_dir.clone(),
                new_stem: e.stem.clone(),
                files: e.files.iter().map(|f| FileMove { from: f.rel_path.clone(), to: f.rel_path.clone() }).collect(),
                status: ItemStatus::Unchanged,
                category,
                note: Some(format!("Stays in your \"{}\" folder.", top.unwrap_or_default())),
            });
            continue;
        }
        let cat_folder = layout.category_folder(e.kind, category.as_deref());
        let maker = c.and_then(|c| c.manufacturer.clone()).unwrap_or_else(|| layout.unknown_manufacturer.clone());
        let mut raw = match layout.mode {
            Mode::Category => cat_folder.clone(),
            Mode::Manufacturer => maker.clone(),
            Mode::Hybrid => format!("{cat_folder}/{maker}"),
            Mode::Custom => c
                .and_then(|c| c.custom_folder.clone())
                .or_else(|| category.as_ref().and_then(|k| layout.custom_paths.get(k).cloned()))
                .unwrap_or_else(|| cat_folder.clone()),
        };
        if layout.subcategory_folders && layout.mode != Mode::Manufacturer {
            if let Some(s) = c.and_then(|c| c.subcategory.clone()) {
                raw = format!("{raw}/{s}");
            }
        }
        let mut seg_warnings = Vec::new();
        let segs = safe_path(&raw, &mut seg_warnings);
        for w in seg_warnings {
            if warned.insert(w.clone()) {
                warnings.push(w);
            }
        }
        let mut to_dir = std::iter::once(e.kind.folder().to_string()).chain(segs).collect::<Vec<_>>().join("/");

        let mut wanted_stem = match c {
            Some(c) if layout.strip_prefixes && c.prefix.is_some() => c.display_name.clone(),
            _ => e.stem.clone(),
        };
        let mut follows = false;
        if let Some((dir, stem)) = follow.get(&e.id).and_then(|t| placed.get(t)) {
            to_dir = dir.clone();
            wanted_stem = stem.clone();
            follows = true;
        }
        let (wanted_stem, _) = sanitize_segment(&wanted_stem);

        // Find a free name in the destination folder. Never overwrite.
        let mut new_stem = wanted_stem.clone();
        let mut n = 1;
        let mut note = None;
        loop {
            let dests: Vec<String> = e.files.iter().map(|f| format!("{to_dir}/{}", rename_file(&f.rel_path, &e.stem, &new_stem))).collect();
            if dests.iter().all(|d| !taken.contains(&d.to_lowercase())) {
                for d in &dests {
                    taken.insert(d.to_lowercase());
                }
                break;
            }
            n += 1;
            new_stem = format!("{wanted_stem} ({n})");
            note = Some(format!(
                "Another entry already uses the name \"{wanted_stem}\" in {to_dir}. This one will be called \"{new_stem}\" so nothing is overwritten."
            ));
        }
        if note.is_some() {
            stats.conflicts += 1;
        } else if follows {
            note = Some("These files belong to a preset in another folder. They move next to it.".into());
        }
        placed.insert(e.id.clone(), (to_dir.clone(), new_stem.clone()));

        let files: Vec<FileMove> = e
            .files
            .iter()
            .map(|f| FileMove { from: f.rel_path.clone(), to: format!("{to_dir}/{}", rename_file(&f.rel_path, &e.stem, &new_stem)) })
            .collect();
        for f in &files {
            let full = inv.root.len() + 1 + f.to.len();
            if full > MAX_PATH {
                blockers.push(format!(
                    "The path for \"{}\" would be {full} characters long. Windows programs like FL Studio may not open paths over {MAX_PATH} characters. Turn off numbering, shorten folder names, or pick another mode.",
                    e.stem
                ));
                break;
            }
        }
        let moved = !files[0].from.eq(&files[0].to) && to_dir != e.rel_dir;
        let renamed = new_stem != e.stem;
        let status = if files.iter().all(|f| f.from == f.to) {
            ItemStatus::Unchanged
        } else if renamed {
            ItemStatus::Rename
        } else {
            ItemStatus::Move
        };
        match status {
            ItemStatus::Unchanged => stats.unchanged += 1,
            ItemStatus::Rename => {
                stats.renamed += 1;
                if moved {
                    stats.moved += 1;
                }
            }
            _ => stats.moved += 1,
        }
        after.insert(&to_dir.split('/').collect::<Vec<_>>(), new_stem.clone());
        items.push(PlanItem {
            entry_id: e.id.clone(),
            kind: e.kind,
            name: e.stem.clone(),
            from_dir: e.rel_dir.clone(),
            to_dir,
            new_stem,
            files,
            status,
            category,
            note,
        });
    }

    for l in &inv.loose_files {
        let parts: Vec<&str> = l.file.rel_path.split('/').collect();
        let (dir, name) = parts.split_at(parts.len() - 1);
        after.insert(dir, format!("{} (kept)", name[0]));
        before.insert(dir, name[0].to_string());
    }

    // Optional empty category folders.
    let mut empty_folders = Vec::new();
    if layout.include_empty && matches!(layout.mode, Mode::Category | Mode::Hybrid) {
        for kind in Kind::all() {
            for def in layout.defs(kind) {
                let p = format!("{}/{}", kind.folder(), layout.category_folder(kind, Some(&def.name)));
                if !items.iter().any(|i| i.to_dir.to_lowercase().starts_with(&p.to_lowercase())) {
                    after.insert(&p.split('/').collect::<Vec<_>>(), String::new());
                    empty_folders.push(p);
                }
            }
        }
        for n in after.children.iter_mut() {
            strip_blank(n);
        }
    }

    // Case-insensitive duplicate check across everything (belt and braces).
    let mut seen = HashSet::new();
    for i in &items {
        for f in &i.files {
            if !f.to.is_empty() && !seen.insert(f.to.to_lowercase()) {
                blockers.push(format!("Two files would end up at {}. This is a bug; nothing will be changed.", f.to));
            }
        }
    }

    stats.folders_before = count_folders(&before);
    stats.folders_after = count_folders(&after);
    before.sort();
    after.sort();
    let tree_bytes = inv.entries.iter().map(|e| e.total_size).sum::<u64>() + inv.loose_files.iter().map(|l| l.file.size).sum::<u64>();
    blockers.dedup();
    Plan { root: inv.root.clone(), items, kept_files, empty_folders, warnings, blockers, before, after, stats, tree_bytes }
}

/// Entries with no preset whose name matches exactly one preset entry of the same kind
/// that lacks those file types. Maps companion id -> preset id.
fn companion_targets(inv: &Inventory) -> HashMap<String, String> {
    let ext = |e: &Entry| -> HashSet<String> { e.files.iter().map(|f| split_name(f.rel_path.rsplit('/').next().unwrap_or("")).1.to_lowercase()).collect() };
    let mut by_stem: HashMap<(Kind, String), Vec<&Entry>> = HashMap::new();
    for e in inv.entries.iter().filter(|e| e.has_preset) {
        by_stem.entry((e.kind, e.stem.to_lowercase())).or_default().push(e);
    }
    let mut out = HashMap::new();
    for e in inv.entries.iter().filter(|e| !e.has_preset) {
        if let Some(v) = by_stem.get(&(e.kind, e.stem.to_lowercase())) {
            let mine = ext(e);
            let fits: Vec<&&Entry> = v.iter().filter(|t| ext(t).is_disjoint(&mine)).collect();
            if fits.len() == 1 {
                out.insert(e.id.clone(), fits[0].id.clone());
            }
        }
    }
    out
}

fn strip_blank(n: &mut TreeNode) {
    n.entries.retain(|e| !e.is_empty());
    for c in &mut n.children {
        strip_blank(c);
    }
}

fn count_folders(n: &TreeNode) -> usize {
    n.children.iter().map(|c| 1 + count_folders(c)).sum()
}
