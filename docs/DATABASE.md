# Local database schema

CtrlRoom stores its own data in SQLite at `%LOCALAPPDATA%\CtrlRoom\ctrlroom.sqlite`. It never holds the only copy of an FL Studio file. Deleting it loses your corrections, favorites and collections, but not your plugins or presets.

The schema is created in `crates/ctrlroom-core/src/store.rs` (`SCHEMA`).

| Table | Purpose |
|---|---|
| `app_settings` | Key/value JSON. `settings` holds the database path, layout, backup folder and view. |
| `plugins` | One row per underlying plugin (`plugin_key` = normalized name from FL Studio's scan data). Separate from entries. |
| `plugin_entries` | One row per Plugin database entry (an `.fst`/`.nfo` group). Several entries can share one plugin. Tracks first and last seen, whether it is still present and whether it was reviewed (drives "Recently Added"). |
| `manufacturers` | Every manufacturer name seen. |
| `categories` | Reserved for user-defined category trees. Category names and numbers currently live in the layout settings. |
| `tags`, `plugin_tags` | Tags per entry (mirrors the tags in `user_overrides`). |
| `collections`, `collection_members` | Your own groupings. They do not change FL Studio folders. |
| `classification_rules` | Reserved for rules edited in the app. Today, extra rules go in `user-rules.json`. |
| `user_overrides` | Your corrections per entry as JSON: manufacturer, category, subcategory, tags, notes, favorite, custom folder. Always win. |
| `layout_profiles` | Saved layouts by name. |
| `scans` | History: time, root, entry count, new and removed counts. |
| `backups` | Index of backups (the manifest on disk is the source of truth). |
| `transactions` | Finished organize, undo and restore runs. |

## Entry identity

An entry id is `<kind>:<lowercase file name without extension>`, for example `effect:comp the glue`. A second entry with the same name gets `#2`. Moving an entry between folders keeps its id, so corrections follow it. When CtrlRoom renames an entry (prefix removal or a name clash), it moves your corrections to the new id after the change succeeds.

The plugin identity (`plugin_key`) comes from FL Studio's scan data when it can be matched, otherwise from the entry's `.nfo` name or its file name without your prefix.
