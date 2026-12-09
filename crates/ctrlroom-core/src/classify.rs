//! Automatic identification. Everything here is local and rule based: CtrlRoom never runs
//! plugin binaries and never invents facts. When evidence is missing, the answer is
//! "unknown" or "Uncategorized".

use crate::model::*;
use crate::nfo;
use crate::util::normalize_name;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub const BUNDLED_CATEGORIES: &str = include_str!("../../../rules/categories.json");
pub const BUNDLED_PLUGINS: &str = include_str!("../../../rules/plugins.json");
pub const BUNDLED_FAVORITES: &str = include_str!("../../../rules/favorites.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryDef {
    pub name: String,
    pub number: u32,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub subcategories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrefixDef {
    pub category: String,
    pub subcategory: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeywordDef {
    pub word: String,
    pub category: String,
    pub subcategory: Option<String>,
    /// token (default), prefix, suffix or contains
    #[serde(rename = "match", default)]
    pub mode: Option<String>,
    pub kind: Option<Kind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UncategorizedDef {
    pub name: String,
    pub number: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryRules {
    pub uncategorized: UncategorizedDef,
    pub effect_categories: Vec<CategoryDef>,
    pub generator_categories: Vec<CategoryDef>,
    pub prefixes: BTreeMap<String, PrefixDef>,
    pub keywords: Vec<KeywordDef>,
    pub vendor_aliases: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginRule {
    pub patterns: Vec<String>,
    pub name: String,
    pub manufacturer: Option<String>,
    pub kind: Option<Kind>,
    pub category: String,
    pub subcategory: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PluginRuleFile {
    plugins: Vec<PluginRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FavoritesFile {
    favorites: Vec<String>,
}

/// All knowledge used for classification.
#[derive(Debug, Clone)]
pub struct Rules {
    pub categories: CategoryRules,
    pub plugins: Vec<PluginRule>,
    pub default_favorites: HashSet<String>,
    /// Top level folders that are never treated as categories (and never moved).
    pub keep_folders: Vec<String>,
}

impl Rules {
    pub fn bundled() -> Result<Rules> {
        let categories: CategoryRules = serde_json::from_str(BUNDLED_CATEGORIES).context("categories.json")?;
        let plugins: PluginRuleFile = serde_json::from_str(BUNDLED_PLUGINS).context("plugins.json")?;
        let favs: FavoritesFile = serde_json::from_str(BUNDLED_FAVORITES).context("favorites.json")?;
        Ok(Rules {
            categories,
            plugins: plugins.plugins,
            default_favorites: favs.favorites.iter().map(|f| normalize_name(f)).collect(),
            keep_folders: vec!["FAVORITES".into()],
        })
    }

    /// Bundled rules plus the user's own `user-rules.json` (same format as plugins.json).
    /// User rules are checked first.
    pub fn load(user_rules: Option<&Path>) -> Result<Rules> {
        let mut r = Rules::bundled()?;
        if let Some(p) = user_rules {
            if p.exists() {
                let text = std::fs::read_to_string(p)?;
                let extra: PluginRuleFile = serde_json::from_str(&text).with_context(|| format!("reading {}", p.display()))?;
                let mut all = extra.plugins;
                all.extend(r.plugins);
                r.plugins = all;
            }
        }
        Ok(r)
    }

    pub fn categories_for(&self, kind: Kind) -> &[CategoryDef] {
        match kind {
            Kind::Effect => &self.categories.effect_categories,
            Kind::Generator => &self.categories.generator_categories,
        }
    }

    pub fn canonical_vendor(&self, v: &str) -> String {
        let n = normalize_name(v);
        self.categories
            .vendor_aliases
            .iter()
            .find(|(k, _)| normalize_name(k) == n)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| v.trim().to_string())
    }

    /// Match a free-text folder or category name to a known category for this kind.
    pub fn category_from_label(&self, kind: Kind, label: &str) -> Option<String> {
        let clean = clean_label(label).to_lowercase();
        let find = |t: &str| {
            let t = t.trim();
            if t.is_empty() {
                return None;
            }
            self.categories_for(kind)
                .iter()
                .find(|c| c.name.to_lowercase() == t || c.aliases.iter().any(|a| a == t))
                .map(|c| c.name.clone())
        };
        // "FX (Creative)" -> try the whole label, then without the brackets.
        find(&clean).or_else(|| clean.split_once('(').and_then(|(head, _)| find(head)))
    }

    /// Is this a known plugin maker (used to tell maker folders from category folders)?
    pub fn is_known_vendor(&self, label: &str) -> bool {
        let n = normalize_name(label);
        !n.is_empty()
            && (self.categories.vendor_aliases.iter().any(|(k, v)| normalize_name(k) == n || normalize_name(v) == n)
                || self.plugins.iter().any(|r| r.manufacturer.as_deref().is_some_and(|m| normalize_name(m) == n)))
    }
}

/// Map a category a plugin declares (VST3 sub categories like "Dynamics", "Synth") to ours.
pub fn category_from_plugin_label(rules: &Rules, kind: Kind, label: &str) -> Option<String> {
    let l = label.trim().to_lowercase();
    let mapped = match (kind, l.as_str()) {
        (_, "fx" | "instrument" | "mono" | "stereo" | "surround" | "up-downmix" | "external" | "onlyrt" | "onlyofflineprocess" | "nooffline") => return None,
        (Kind::Effect, "eq") => "EQ",
        (Kind::Effect, "dynamics") => "Dynamics",
        (Kind::Effect, "distortion") => "Saturation",
        (Kind::Effect, "reverb") => "Reverb",
        (Kind::Effect, "delay") => "Delay",
        (Kind::Effect, "modulation") => "Modulation",
        (Kind::Effect, "pitch shift") => "Pitch Correction",
        (Kind::Effect, "spatial") => "Stereo Imaging",
        (Kind::Effect, "mastering") => "Mastering",
        (Kind::Effect, "restoration") => "Restoration",
        (Kind::Effect, "analyzer") => "Metering",
        (Kind::Effect, "tools" | "network") => "Utility",
        (Kind::Effect, "filter" | "generator") => "Creative FX",
        (Kind::Generator, "synth") => "Synthesizers",
        (Kind::Generator, "sampler") => "Samplers",
        (Kind::Generator, "drum") => "Drums and Percussion",
        (Kind::Generator, "piano") => "Keys and Pianos",
        _ => return rules.category_from_label(kind, label),
    };
    rules.categories_for(kind).iter().find(|c| c.name == mapped).map(|c| c.name.clone())
}

/// Folder label without numbering or icons: "01 - 🎛️ EQ" -> "EQ", "⭐ FAVORITES" -> "FAVORITES".
pub fn clean_label(s: &str) -> String {
    let mut t = s.trim();
    for _ in 0..3 {
        t = t.trim_matches(|c: char| !c.is_alphanumeric() && c != '(' && c != ')');
        t = strip_numbering(t);
    }
    t.trim().to_string()
}

/// Folders FL Studio makes by itself from the plugin's own type ("Fx-EQ", "Instrument-Synth", "New").
pub fn is_fl_auto_folder(label: &str) -> bool {
    let l = label.trim().to_lowercase();
    matches!(l.as_str(), "fx" | "instrument" | "new") || l.starts_with("fx-") || l.starts_with("instrument-")
}

/// Category hint from an FL auto folder: the first part FL listed that CtrlRoom knows.
pub fn category_from_auto_folder(rules: &Rules, kind: Kind, label: &str) -> Option<String> {
    label.split('-').skip(1).find_map(|part| rules.category_from_label(kind, part))
}

/// Is this top level folder one the user asked CtrlRoom to leave alone?
pub fn is_kept_folder(keep: &[String], label: &str) -> bool {
    let c = clean_label(label);
    keep.iter().any(|k| clean_label(k).eq_ignore_ascii_case(&c))
}

/// "04 - Reverb" -> "Reverb", "04 Reverb" -> "Reverb", "Reverb" -> "Reverb".
pub fn strip_numbering(s: &str) -> &str {
    let t = s.trim();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > 3 {
        return t;
    }
    let rest = t[digits..].trim_start_matches([' ', '-', '.', '_', ')']);
    if rest.is_empty() {
        t
    } else {
        rest
    }
}

/// Split a name into lowercase word tokens, also splitting CamelCase ("ValhallaVintageVerb").
pub fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in s.chars() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev = None;
            continue;
        }
        if let Some(p) = prev {
            let camel = p.is_lowercase() && c.is_uppercase();
            let digit_edge = p.is_alphabetic() != c.is_alphabetic();
            if (camel || digit_edge) && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
        cur.extend(c.to_lowercase());
        prev = Some(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Detect a user category prefix such as "COMP " in "COMP The Glue".
pub fn split_prefix<'a>(rules: &Rules, name: &'a str) -> (Option<String>, &'a str) {
    let trimmed = name.trim_start();
    if let Some((first, rest)) = trimmed.split_once(' ') {
        let is_caps = first.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && first.chars().any(|c| c.is_ascii_uppercase());
        if is_caps && !rest.trim().is_empty() && rules.categories.prefixes.contains_key(first) {
            return (Some(first.to_string()), rest.trim_start());
        }
    }
    (None, trimmed)
}

pub struct InstalledIndex<'a> {
    /// Normalized maker names seen in FL Studio's scan data and in presets.
    pub vendors: HashSet<String>,
    by_name: HashMap<String, Vec<&'a InstalledPlugin>>,
    names: Vec<(String, &'a InstalledPlugin)>,
}

impl<'a> InstalledIndex<'a> {
    pub fn new(list: &'a [InstalledPlugin]) -> Self {
        let mut by_name: HashMap<String, Vec<&InstalledPlugin>> = HashMap::new();
        let mut names = Vec::new();
        for p in list {
            let n = normalize_name(&p.name);
            if n.is_empty() {
                continue;
            }
            by_name.entry(n.clone()).or_default().push(p);
            names.push((n, p));
        }
        names.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
        let vendors = list.iter().filter_map(|p| p.vendor.as_deref()).map(normalize_name).filter(|v| !v.is_empty()).collect();
        InstalledIndex { vendors, by_name, names }
    }

    /// Find the installed plugin this entry most likely refers to.
    pub fn find(&self, kind: Kind, candidates: &[String]) -> Option<&'a InstalledPlugin> {
        let pick = |v: &Vec<&'a InstalledPlugin>| -> Option<&'a InstalledPlugin> {
            v.iter()
                .find(|p| p.kind == Some(kind) && p.format.as_deref() == Some("VST3"))
                .or_else(|| v.iter().find(|p| p.kind == Some(kind)))
                .or_else(|| v.first())
                .copied()
        };
        for c in candidates {
            let n = normalize_name(c);
            if let Some(v) = self.by_name.get(&n) {
                return pick(v);
            }
        }
        // Loose match: the longest installed name contained in the entry name (or the reverse).
        for c in candidates {
            let n = normalize_name(c);
            if n.len() < 5 {
                continue;
            }
            for (iname, p) in &self.names {
                if iname.len() >= 5 && (n.contains(iname.as_str()) || iname.contains(n.as_str())) && p.kind.is_none_or(|k| k == kind) {
                    return Some(p);
                }
            }
        }
        None
    }
}

pub fn match_rule<'r>(rules: &'r Rules, kind: Kind, names: &[String]) -> Option<&'r PluginRule> {
    let mut best: Option<(&PluginRule, usize)> = None;
    for name in names {
        let n = normalize_name(name);
        if n.is_empty() {
            continue;
        }
        for r in &rules.plugins {
            if r.kind.is_some_and(|k| k != kind) {
                continue;
            }
            for p in &r.patterns {
                let ok = if p.len() < 4 { n == *p || n.starts_with(p.as_str()) && n[p.len()..].chars().all(|c| c.is_ascii_digit()) } else { n.contains(p.as_str()) };
                if ok && best.is_none_or(|(_, l)| p.len() > l) {
                    best = Some((r, p.len()));
                }
            }
        }
    }
    best.map(|(r, _)| r)
}

fn match_keyword<'r>(rules: &'r Rules, kind: Kind, name: &str) -> Option<&'r KeywordDef> {
    let toks = tokens(name);
    let norm = normalize_name(name);
    rules.categories.keywords.iter().find(|k| {
        if k.kind.is_some_and(|kk| kk != kind) {
            return false;
        }
        // Keywords for categories of the other kind are ignored.
        if !rules.categories_for(kind).iter().any(|c| c.name == k.category) {
            return false;
        }
        match k.mode.as_deref().unwrap_or("token") {
            "prefix" => toks.iter().any(|t| t.starts_with(&k.word)),
            "suffix" => toks.iter().any(|t| t.ends_with(&k.word)),
            "contains" => norm.contains(&k.word),
            _ => toks.contains(&k.word),
        }
    })
}

/// Effect or instrument, for plugin lists that do not say (Pro Tools AAX bundles).
/// Uses only CtrlRoom's library and instrument keywords. `None` when there is no evidence.
pub fn guess_kind(rules: &Rules, names: &[String]) -> Option<(Kind, String)> {
    if let Some(r) = match_rule(rules, Kind::Generator, names).filter(|r| r.kind == Some(Kind::Generator)) {
        return Some((Kind::Generator, format!("Known instrument \"{}\"", r.name)));
    }
    if let Some(r) = match_rule(rules, Kind::Effect, names).filter(|r| r.kind != Some(Kind::Generator)) {
        return Some((Kind::Effect, format!("Known effect \"{}\"", r.name)));
    }
    for n in names {
        if let Some(k) = match_keyword(rules, Kind::Generator, n).filter(|k| k.kind == Some(Kind::Generator) || rules.categories_for(Kind::Effect).iter().all(|c| c.name != k.category)) {
            return Some((Kind::Generator, format!("Name contains \"{}\"", k.word)));
        }
    }
    None
}

/// Classify every entry. `overrides` are keyed by entry id and always win.
pub fn classify_all(rules: &Rules, inv: &Inventory, overrides: &HashMap<String, Override>) -> Vec<Classification> {
    let mut idx = InstalledIndex::new(&inv.installed);
    idx.vendors.extend(inv.entries.iter().filter_map(|e| e.fst.as_ref()?.vendor.as_deref()).map(normalize_name).filter(|v| !v.is_empty()));
    let mut out: Vec<Classification> = inv.entries.iter().map(|e| classify(rules, &idx, e, overrides.get(&e.id))).collect();
    borrow_from_copies(&mut out);
    out
}

/// When the same plugin sits in more than one place and the user already filed one copy,
/// use that for copies CtrlRoom could not place (or only guessed).
fn borrow_from_copies(cls: &mut [Classification]) {
    let strong = |c: &Classification| matches!(c.category_source, Source::UserOverride | Source::UserPrefix) || (c.category_source == Source::ExistingFolder && c.confidence >= 0.85);
    let mut filed: HashMap<(Kind, String), (String, Option<String>)> = HashMap::new();
    for c in cls.iter().filter(|c| strong(c) && c.category.is_some()) {
        filed.entry((c.kind, c.plugin_key.clone())).or_insert((c.category.clone().unwrap(), c.subcategory.clone()));
    }
    for c in cls.iter_mut() {
        let weak = c.category.is_none() || matches!(c.category_source, Source::Keyword) || (c.category_source == Source::ExistingFolder && c.confidence < 0.85);
        if !weak || c.overridden {
            continue;
        }
        if let Some((cat, sub)) = filed.get(&(c.kind, c.plugin_key.clone())) {
            c.reasons.push(format!("You filed another copy under {cat}"));
            c.category = Some(cat.clone());
            c.subcategory = sub.clone();
            c.category_source = Source::ExistingFolder;
            c.confidence = 0.8;
        }
    }
}

pub fn classify(rules: &Rules, idx: &InstalledIndex, e: &Entry, ov: Option<&Override>) -> Classification {
    let mut reasons = Vec::new();
    let (prefix, rest) = split_prefix(rules, &e.stem);
    let display_name = rest.to_string();
    let nfo_name = nfo::name(&e.nfo).map(str::to_string);
    let fst = e.fst.as_ref();
    let mut names = vec![display_name.clone()];
    for n in [nfo_name.clone(), fst.and_then(|f| f.plugin_name.clone()), fst.and_then(|f| f.display.clone())].into_iter().flatten() {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let installed = idx.find(e.kind, &names);
    if let Some(p) = installed {
        if !names.contains(&p.name) {
            names.push(p.name.clone());
        }
        reasons.push(format!("Matched FL Studio's scan entry \"{}\"", p.name));
    }
    let plugin_key = normalize_name(installed.map(|p| p.name.as_str()).or(nfo_name.as_deref()).unwrap_or(&display_name));
    let rule = match_rule(rules, e.kind, &names);

    // ---- category ----
    let mut category = None;
    let mut subcategory = None;
    let mut category_source = Source::Unknown;
    let mut confidence: f32 = 0.0;
    if let Some(px) = &prefix {
        if let Some(def) = rules.categories.prefixes.get(px) {
            if rules.categories_for(e.kind).iter().any(|c| c.name == def.category) {
                category = Some(def.category.clone());
                subcategory = def.subcategory.clone();
                category_source = Source::UserPrefix;
                confidence = 0.9;
                reasons.push(format!("Your name prefix \"{px}\" means {}", def.category));
            }
        }
    }
    // Folders the user made: deepest first, skipping the Effects/Generators level.
    // The user's own sorting beats CtrlRoom's library. FL Studio's auto folders do not.
    let parts: Vec<&str> = e.rel_dir.split('/').skip(1).collect();
    let in_auto = parts.first().is_some_and(|p| is_fl_auto_folder(p));
    if category.is_none() && !in_auto {
        for part in parts.iter().rev() {
            if let Some(c) = rules.category_from_label(e.kind, part) {
                reasons.push(format!("You put it in a folder named \"{}\"", clean_label(part)));
                category = Some(c);
                category_source = Source::ExistingFolder;
                confidence = 0.85;
                break;
            }
        }
    }
    if let Some(r) = rule {
        if category.is_none() {
            category = Some(r.category.clone());
            subcategory = r.subcategory.clone();
            category_source = Source::BundledRule;
            confidence = 0.9;
            reasons.push(format!("Known plugin \"{}\" in CtrlRoom's library", r.name));
        } else if category.as_deref() == Some(r.category.as_str()) {
            if r.subcategory.is_some() {
                subcategory = r.subcategory.clone();
            }
            confidence = 0.98;
            reasons.push(format!("Known plugin \"{}\" agrees", r.name));
        }
    }
    if category.is_none() && in_auto {
        if let Some(c) = parts.first().and_then(|p| category_from_auto_folder(rules, e.kind, p)) {
            reasons.push(format!("FL Studio filed it under \"{}\"", parts[0]));
            category = Some(c);
            category_source = Source::ExistingFolder;
            confidence = 0.65;
        }
    }
    // Categories the plugin declares about itself (VST3 "Fx|EQ"), stored by the Reason and
    // Pro Tools scans under `plugin_categories`. FL Studio's scan data never has this key.
    if category.is_none() {
        if let Some(cats) = installed.and_then(|p| p.nfo.get("plugin_categories")) {
            if let Some((label, c)) = cats.split('|').find_map(|l| category_from_plugin_label(rules, e.kind, l).map(|c| (l, c))) {
                reasons.push(format!("The plugin calls itself \"{}\"", label.trim()));
                category = Some(c);
                category_source = Source::InstalledMetadata;
                confidence = 0.7;
            }
        }
    }
    if category.is_none() {
        for n in &names {
            if let Some(k) = match_keyword(rules, e.kind, n) {
                category = Some(k.category.clone());
                subcategory = k.subcategory.clone();
                category_source = Source::Keyword;
                confidence = 0.5;
                reasons.push(format!("Name contains \"{}\"", k.word));
                break;
            }
        }
    }
    if subcategory.is_none() {
        if let Some(c) = &category {
            if let Some(k) = names.iter().find_map(|n| match_keyword(rules, e.kind, n)).filter(|k| &k.category == c) {
                subcategory = k.subcategory.clone();
            }
        }
    }

    // ---- manufacturer ----
    let mut manufacturer = None;
    let mut manufacturer_source = Source::Unknown;
    if let Some(v) = installed.and_then(|p| p.vendor.as_deref()).filter(|v| !v.trim().is_empty()) {
        manufacturer = Some(rules.canonical_vendor(v));
        manufacturer_source = Source::InstalledMetadata;
    } else if let Some(v) = fst.and_then(|f| f.vendor.as_deref()).filter(|v| !v.trim().is_empty()) {
        manufacturer = Some(rules.canonical_vendor(v));
        manufacturer_source = Source::EntryMetadata;
    } else if let Some(v) = nfo::vendor(&e.nfo) {
        manufacturer = Some(rules.canonical_vendor(v));
        manufacturer_source = Source::EntryMetadata;
    } else if let Some(m) = rule.and_then(|r| r.manufacturer.clone()) {
        manufacturer = Some(m);
        manufacturer_source = Source::BundledRule;
    }

    let mut tags: Vec<String> = rule.map(|r| r.tags.clone()).unwrap_or_default();
    let format = installed.and_then(|p| p.format.clone()).or_else(|| fst.and_then(|f| f.format.clone()));
    let default_fav = rules.default_favorites.contains(&normalize_name(&e.stem));

    let mut c = Classification {
        entry_id: e.id.clone(),
        kind: e.kind,
        display_name,
        plugin_key,
        prefix,
        manufacturer,
        manufacturer_source,
        category,
        subcategory,
        category_source,
        confidence,
        tags: Vec::new(),
        format,
        reasons,
        favorite: default_fav,
        notes: String::new(),
        custom_folder: None,
        hidden: false,
        overridden: false,
    };

    if let Some(o) = ov {
        if *o != Override::default() {
            c.overridden = true;
        }
        if let Some(m) = &o.manufacturer {
            c.manufacturer = if m.trim().is_empty() { None } else { Some(m.clone()) };
            c.manufacturer_source = Source::UserOverride;
        }
        if let Some(cat) = &o.category {
            c.category = if cat.trim().is_empty() { None } else { Some(cat.clone()) };
            c.category_source = Source::UserOverride;
            c.confidence = 1.0;
            if o.subcategory.is_none() {
                c.subcategory = None;
            }
            c.reasons.insert(0, "You set this category".into());
        }
        if let Some(s) = &o.subcategory {
            c.subcategory = if s.trim().is_empty() { None } else { Some(s.clone()) };
        }
        if let Some(t) = &o.tags {
            tags = t.clone();
        }
        if let Some(n) = &o.notes {
            c.notes = n.clone();
        }
        if let Some(f) = o.favorite {
            c.favorite = f;
        }
        c.custom_folder = o.custom_folder.clone().filter(|s| !s.trim().is_empty());
        c.hidden = o.hidden.unwrap_or(false);
    }
    let mut seen = HashSet::new();
    tags.retain(|t| seen.insert(t.to_lowercase()));
    c.tags = tags;
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_camel_case() {
        assert_eq!(tokens("ValhallaVintageVerb"), vec!["valhalla", "vintage", "verb"]);
        assert_eq!(tokens("Pro-Q 4"), vec!["pro", "q", "4"]);
        assert_eq!(tokens("smartEQ4"), vec!["smart", "eq", "4"]);
    }

    #[test]
    fn strips_numbering() {
        assert_eq!(strip_numbering("04 - Reverb"), "Reverb");
        assert_eq!(strip_numbering("99 Uncategorized"), "Uncategorized");
        assert_eq!(strip_numbering("1176"), "1176");
    }

    #[test]
    fn detects_user_prefix() {
        let r = Rules::bundled().unwrap();
        assert_eq!(split_prefix(&r, "COMP The Glue"), (Some("COMP".into()), "The Glue"));
        assert_eq!(split_prefix(&r, "FX ICONS"), (Some("FX".into()), "ICONS"));
        assert_eq!(split_prefix(&r, "Comp The Glue").0, None);
        assert_eq!(split_prefix(&r, "EQ").0, None);
    }

    #[test]
    fn bundled_rules_load() {
        let r = Rules::bundled().unwrap();
        assert!(r.plugins.len() > 150);
        assert!(r.default_favorites.contains(&normalize_name("EQ Pro-Q 4")));
        for p in &r.plugins {
            let cats = r.categories_for(p.kind.unwrap_or(Kind::Effect));
            assert!(cats.iter().any(|c| c.name == p.category), "rule {} has unknown category {}", p.name, p.category);
        }
    }
}
