//! CtrlRoom's own local database (SQLite). It holds settings, the user's corrections,
//! scan history and collections. It never holds the only copy of any FL Studio file.

use crate::model::*;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
-- One row per underlying plugin (identity separate from database entries).
CREATE TABLE IF NOT EXISTS plugins (
    plugin_key TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    manufacturer TEXT,
    format TEXT,
    first_seen TEXT NOT NULL,
    last_seen TEXT NOT NULL
);
-- One row per plugin database entry (an .fst/.nfo group). Several entries can share a plugin.
CREATE TABLE IF NOT EXISTS plugin_entries (
    entry_id TEXT PRIMARY KEY,
    plugin_key TEXT NOT NULL,
    kind TEXT NOT NULL,
    stem TEXT NOT NULL,
    rel_dir TEXT NOT NULL,
    first_seen TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    present INTEGER NOT NULL DEFAULT 1,
    reviewed INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS manufacturers (
    name TEXT PRIMARY KEY
);
CREATE TABLE IF NOT EXISTS categories (
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    number INTEGER,
    parent TEXT,
    PRIMARY KEY (kind, name)
);
CREATE TABLE IF NOT EXISTS tags (
    name TEXT PRIMARY KEY
);
CREATE TABLE IF NOT EXISTS plugin_tags (
    entry_id TEXT NOT NULL,
    tag TEXT NOT NULL,
    PRIMARY KEY (entry_id, tag)
);
CREATE TABLE IF NOT EXISTS collections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS collection_members (
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    entry_id TEXT NOT NULL,
    PRIMARY KEY (collection_id, entry_id)
);
-- User-written classification rules (same shape as rules/plugins.json entries).
CREATE TABLE IF NOT EXISTS classification_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);
-- The user's corrections. Always win over automatic classification.
CREATE TABLE IF NOT EXISTS user_overrides (
    entry_id TEXT PRIMARY KEY,
    override_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS layout_profiles (
    name TEXT PRIMARY KEY,
    layout_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS scans (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scanned_at TEXT NOT NULL,
    root TEXT NOT NULL,
    entry_count INTEGER NOT NULL,
    new_count INTEGER NOT NULL,
    removed_count INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS backups (
    id TEXT PRIMARY KEY,
    created_at TEXT NOT NULL,
    source_root TEXT NOT NULL,
    file_count INTEGER NOT NULL,
    total_bytes INTEGER NOT NULL,
    verified INTEGER NOT NULL,
    reason TEXT
);
CREATE TABLE IF NOT EXISTS transactions (
    id TEXT PRIMARY KEY,
    action TEXT NOT NULL,
    finished_at TEXT NOT NULL,
    backup_id TEXT,
    files_written INTEGER NOT NULL,
    entries_moved INTEGER NOT NULL,
    validated INTEGER NOT NULL
);
"#;

pub struct Store {
    conn: Connection,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScanDiff {
    pub new_entries: Vec<String>,
    pub removed_entries: Vec<String>,
    pub first_scan: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub members: Vec<String>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn })
    }

    pub fn open_in_memory() -> Result<Store> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn })
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let v: Option<String> = self.conn.query_row("SELECT value FROM app_settings WHERE key=?1", [key], |r| r.get(0)).optional()?;
        Ok(match v {
            Some(s) => serde_json::from_str(&s).ok(),
            None => None,
        })
    }

    pub fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.conn.execute(
            "INSERT INTO app_settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, serde_json::to_string(value)?],
        )?;
        Ok(())
    }

    pub fn overrides(&self) -> Result<HashMap<String, Override>> {
        let mut st = self.conn.prepare("SELECT entry_id, override_json FROM user_overrides")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = HashMap::new();
        for row in rows {
            let (id, json) = row?;
            if let Ok(o) = serde_json::from_str(&json) {
                out.insert(id, o);
            }
        }
        Ok(out)
    }

    pub fn get_override(&self, id: &str) -> Result<Override> {
        let v: Option<String> = self.conn.query_row("SELECT override_json FROM user_overrides WHERE entry_id=?1", [id], |r| r.get(0)).optional()?;
        Ok(v.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }

    pub fn set_override(&self, id: &str, o: &Override) -> Result<()> {
        if *o == Override::default() {
            self.conn.execute("DELETE FROM user_overrides WHERE entry_id=?1", [id])?;
        } else {
            self.conn.execute(
                "INSERT INTO user_overrides(entry_id, override_json, updated_at) VALUES(?1,?2,?3)
                 ON CONFLICT(entry_id) DO UPDATE SET override_json=excluded.override_json, updated_at=excluded.updated_at",
                params![id, serde_json::to_string(o)?, crate::util::now_iso()],
            )?;
        }
        self.conn.execute("DELETE FROM plugin_tags WHERE entry_id=?1", [id])?;
        if let Some(tags) = &o.tags {
            for t in tags {
                self.conn.execute("INSERT OR IGNORE INTO tags(name) VALUES(?1)", [t])?;
                self.conn.execute("INSERT OR IGNORE INTO plugin_tags(entry_id, tag) VALUES(?1,?2)", [id, t])?;
            }
        }
        Ok(())
    }

    pub fn clear_override(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM user_overrides WHERE entry_id=?1", [id])?;
        self.conn.execute("DELETE FROM plugin_tags WHERE entry_id=?1", [id])?;
        Ok(())
    }

    /// After entries were renamed, move their saved corrections to the new ids.
    pub fn migrate_ids(&self, map: &BTreeMap<String, String>) -> Result<()> {
        for (old, new) in map {
            self.conn.execute("UPDATE OR REPLACE user_overrides SET entry_id=?2 WHERE entry_id=?1", [old, new])?;
            self.conn.execute("UPDATE OR REPLACE plugin_tags SET entry_id=?2 WHERE entry_id=?1", [old, new])?;
            self.conn.execute("UPDATE OR REPLACE collection_members SET entry_id=?2 WHERE entry_id=?1", [old, new])?;
            self.conn.execute("UPDATE OR REPLACE plugin_entries SET entry_id=?2 WHERE entry_id=?1", [old, new])?;
        }
        Ok(())
    }

    /// Record a scan and work out which entries are new since the last one.
    pub fn record_scan(&self, inv: &Inventory, cls: &[Classification]) -> Result<ScanDiff> {
        let now = crate::util::now_iso();
        let first_scan: i64 = self.conn.query_row("SELECT COUNT(*) FROM scans", [], |r| r.get(0))?;
        let mut known: HashMap<String, bool> = HashMap::new();
        {
            let mut st = self.conn.prepare("SELECT entry_id, present FROM plugin_entries")?;
            for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0)))? {
                let (id, present) = row?;
                known.insert(id, present);
            }
        }
        let by_id: HashMap<&str, &Classification> = cls.iter().map(|c| (c.entry_id.as_str(), c)).collect();
        let mut diff = ScanDiff { first_scan: first_scan == 0, ..Default::default() };
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("UPDATE plugin_entries SET present=0", [])?;
        for e in &inv.entries {
            let c = by_id.get(e.id.as_str());
            let key = c.map(|c| c.plugin_key.clone()).unwrap_or_default();
            if !known.contains_key(&e.id) && first_scan > 0 {
                diff.new_entries.push(e.id.clone());
            }
            tx.execute(
                "INSERT INTO plugin_entries(entry_id, plugin_key, kind, stem, rel_dir, first_seen, last_seen, present, reviewed)
                 VALUES(?1,?2,?3,?4,?5,?6,?6,1,?7)
                 ON CONFLICT(entry_id) DO UPDATE SET plugin_key=excluded.plugin_key, stem=excluded.stem, rel_dir=excluded.rel_dir, last_seen=excluded.last_seen, present=1",
                params![e.id, key, e.kind.key(), e.stem, e.rel_dir, now, if first_scan == 0 { 1 } else { 0 }],
            )?;
            if let Some(c) = c {
                tx.execute(
                    "INSERT INTO plugins(plugin_key, name, kind, manufacturer, format, first_seen, last_seen) VALUES(?1,?2,?3,?4,?5,?6,?6)
                     ON CONFLICT(plugin_key) DO UPDATE SET name=excluded.name, manufacturer=excluded.manufacturer, format=excluded.format, last_seen=excluded.last_seen",
                    params![c.plugin_key, c.display_name, c.kind.key(), c.manufacturer, c.format, now],
                )?;
                if let Some(m) = &c.manufacturer {
                    tx.execute("INSERT OR IGNORE INTO manufacturers(name) VALUES(?1)", [m])?;
                }
            }
        }
        for (id, present) in known {
            if present && !inv.entries.iter().any(|e| e.id == id) {
                diff.removed_entries.push(id);
            }
        }
        tx.execute(
            "INSERT INTO scans(scanned_at, root, entry_count, new_count, removed_count) VALUES(?1,?2,?3,?4,?5)",
            params![now, inv.root, inv.entries.len() as i64, diff.new_entries.len() as i64, diff.removed_entries.len() as i64],
        )?;
        tx.commit()?;
        Ok(diff)
    }

    pub fn first_seen(&self) -> Result<HashMap<String, (String, bool)>> {
        let mut st = self.conn.prepare("SELECT entry_id, first_seen, reviewed FROM plugin_entries")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)? != 0)))?;
        let mut out = HashMap::new();
        for row in rows {
            let (id, t, rev) = row?;
            out.insert(id, (t, rev));
        }
        Ok(out)
    }

    pub fn mark_reviewed(&self, ids: &[String]) -> Result<()> {
        for id in ids {
            self.conn.execute("UPDATE plugin_entries SET reviewed=1 WHERE entry_id=?1", [id])?;
        }
        Ok(())
    }

    pub fn last_scan(&self) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT scanned_at FROM scans ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).optional()?)
    }

    pub fn record_transaction(&self, r: &crate::txn::TxnReport) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO transactions(id, action, finished_at, backup_id, files_written, entries_moved, validated) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![r.id, r.action, crate::util::now_iso(), r.backup_id, r.files_written as i64, r.entries_moved as i64, r.validated as i64],
        )?;
        Ok(())
    }

    pub fn record_backup(&self, b: &crate::backup::BackupSummary) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO backups(id, created_at, source_root, file_count, total_bytes, verified, reason) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![b.id, b.created_at, b.source_root, b.file_count as i64, b.total_bytes as i64, b.verified as i64, b.reason],
        )?;
        Ok(())
    }

    // ---- collections ----
    pub fn collections(&self) -> Result<Vec<Collection>> {
        let mut st = self.conn.prepare("SELECT id, name FROM collections ORDER BY name")?;
        let list: Vec<(i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let mut out = Vec::new();
        for (id, name) in list {
            let mut m = self.conn.prepare("SELECT entry_id FROM collection_members WHERE collection_id=?1")?;
            let members = m.query_map([id], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
            out.push(Collection { id, name, members });
        }
        Ok(out)
    }
    pub fn create_collection(&self, name: &str) -> Result<i64> {
        self.conn.execute("INSERT OR IGNORE INTO collections(name, created_at) VALUES(?1,?2)", params![name.trim(), crate::util::now_iso()])?;
        Ok(self.conn.query_row("SELECT id FROM collections WHERE name=?1", [name.trim()], |r| r.get(0))?)
    }
    pub fn rename_collection(&self, id: i64, name: &str) -> Result<()> {
        self.conn.execute("UPDATE collections SET name=?2 WHERE id=?1", params![id, name.trim()])?;
        Ok(())
    }
    pub fn delete_collection(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM collection_members WHERE collection_id=?1", [id])?;
        self.conn.execute("DELETE FROM collections WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn set_collection_members(&self, id: i64, add: &[String], remove: &[String]) -> Result<()> {
        for e in add {
            self.conn.execute("INSERT OR IGNORE INTO collection_members(collection_id, entry_id) VALUES(?1,?2)", params![id, e])?;
        }
        for e in remove {
            self.conn.execute("DELETE FROM collection_members WHERE collection_id=?1 AND entry_id=?2", params![id, e])?;
        }
        Ok(())
    }

    // ---- layout profiles ----
    pub fn profiles(&self) -> Result<Vec<(String, crate::plan::LayoutSettings)>> {
        let mut st = self.conn.prepare("SELECT name, layout_json FROM layout_profiles ORDER BY name")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (n, j) = row?;
            if let Ok(l) = serde_json::from_str(&j) {
                out.push((n, l));
            }
        }
        Ok(out)
    }
    pub fn save_profile(&self, name: &str, layout: &crate::plan::LayoutSettings) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO layout_profiles(name, layout_json, updated_at) VALUES(?1,?2,?3)",
            params![name.trim(), serde_json::to_string(layout)?, crate::util::now_iso()],
        )?;
        Ok(())
    }
    pub fn delete_profile(&self, name: &str) -> Result<()> {
        self.conn.execute("DELETE FROM layout_profiles WHERE name=?1", [name])?;
        Ok(())
    }

    /// When the user renames a category, keep their corrections pointing at it.
    pub fn rename_category_in_overrides(&self, old: &str, new: &str) -> Result<usize> {
        let mut n = 0;
        for (id, mut o) in self.overrides()? {
            if o.category.as_deref() == Some(old) {
                o.category = Some(new.to_string());
                self.set_override(&id, &o)?;
                n += 1;
            }
        }
        Ok(n)
    }
}
