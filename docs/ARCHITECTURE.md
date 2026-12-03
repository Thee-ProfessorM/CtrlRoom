# Architecture

CtrlRoom is a Tauri 2 desktop app. A React interface talks to a Rust engine. All file work happens in Rust.

```
┌──────────────────────────── CtrlRoom.exe ───────────────────────────┐
│  React + TypeScript interface (src/)                                │
│    Gallery · Inspector · Preview · Backups · Settings · Setup       │
│                    │ invoke("scan"), invoke("apply_plan"), ...      │
│  Tauri shell (src-tauri/src/lib.rs)                                 │
│    one Mutex<Engine>, blocking work on a worker thread              │
│                    │                                                │
│  ctrlroom-core (crates/ctrlroom-core)                               │
│    detect → inventory → classify → plan → backup → txn              │
│    store (SQLite) · duplicates · synth (test data)                  │
└─────────────────────────────────────────────────────────────────────┘
```

## Why this stack

The spec preferred Tauri 2, React, TypeScript, Rust and SQLite. That stack was kept. Rust handles the filesystem with precise control over renames, read-only flags and links. Tauri produces a small installer (a few MB) that uses the WebView2 runtime already in Windows 10 and 11. No Electron.

## Engine modules (crates/ctrlroom-core/src)

| Module | Job |
|---|---|
| `detect.rs` | Finds the Plugin database: Windows Documents known folder (follows OneDrive redirection), `%USERPROFILE%\Documents`, OneDrive variables, Image-Line registry paths, older install folders. Manual pick walks down from a parent folder. |
| `inventory.rs` | Phase A. Reads Effects and Generators. Groups files that share a base name (case-insensitive) into one entry (`.fst`, `.nfo`, `.png`, `.bmp`, unknown companions). Reads `Installed` as a read-only inventory of `.nfo` files (`ps_name`, `ps_file_vendorname_0`, format folder). Skips `Installed/*/New` (duplicates) and `VerifiedIDs.nfo`. Hashes every file (SHA-256). Reports links and junctions as blocking problems and never follows them. |
| `nfo.rs` | Tolerant `key=value` reader (UTF-8, UTF-8 BOM, UTF-16, Latin-1). |
| `classify.rs` | Local rules only. Order: user correction, user name prefix (`COMP `, `EQ `...), bundled plugin rule, existing folder name, name keyword, otherwise Uncategorized. Manufacturer: FL Studio scan data, entry `.nfo`, bundled rule, otherwise unknown. Never runs plugin binaries. |
| `plan.rs` | Phases B and C. Destination for every entry by mode (Category, Manufacturer, Hybrid, Custom). Sanitizes Windows names (reserved names, invalid characters, trailing dots). Case-insensitive collision handling by renaming with ` (2)`, never overwriting. Blocks paths over 259 characters. Builds before and after trees. |
| `backup.rs` | Phase D. Copies the whole Plugin database (including Installed) to `Backups/<id>/Plugin database`, writes `manifest.json` with every file's size and hash, re-reads and verifies the copy, deletes a backup that fails verification. |
| `txn.rs` | Phases E to H. See below. |
| `store.rs` | SQLite: settings, user corrections, entries and plugins, scans, collections, layout profiles, backups and transactions. See DATABASE.md. |
| `duplicates.rs` | Groups entries whose names match after removing format and channel words (VST3, x64, Mono, Stereo, copy numbers). Reports only. |
| `engine.rs` | Facade used by the app and the CLI. |
| `synth.rs` | Builds the synthetic FL Studio database used by tests. |

## The transaction (txn.rs)

Replacing two folder trees can never be atomic. CtrlRoom makes it recoverable instead.

1. Preflight: FL Studio not running (`FL64.exe`, `FL.exe`, `FL Studio*.exe`, `ilbridge.exe`), database and trees are not links, enough free space.
2. Re-scan and compare with the preview's fingerprint. Abort if anything changed.
3. Journal written to `Transactions/<id>.json` (state `started`).
4. Backup and verify (state `backup_verified`). Abort on failure, nothing changed.
5. Stage: copy every file to `Presets/.ctrlroom-staging-<id>/Effects|Generators` at its new path. Never overwrite. Verify every hash (state `staged`).
6. Commit (state `committing`): for each tree, rename the live tree to `Presets/.ctrlroom-previous-<id>/`, then rename the staged tree into place. Each rename is journaled before and after. Both folders sit next to the database, so renames are instant and on the same drive.
7. Validate: every expected file present with the expected hash, no extra files, Installed fingerprint unchanged, backup still matches its manifest (state `committed`).
8. Clean up the parked originals and staging (state `done`).

Any error in 5 to 7 triggers rollback: move new trees aside, move parked originals back, verify they exist, clean up (state `rolled_back`).

If the app or computer dies mid-way, the next launch finds the journal. Anything before `committed` is rolled back. Anything at `committed` is cleaned up.

Undo and Restore reuse the same transaction: the source files come from a backup instead of a plan, and a fresh backup of the current state is made first. Installed is never written in any path.

## Interface (src/)

- `App.tsx`: state, sections, selection (click, Ctrl-click, Shift-click, Ctrl+A), drag and drop, toasts, recovery screen, status polling.
- `components/Gallery.tsx`: virtualized grid and list (`@tanstack/react-virtual`), handles thousands of entries.
- `components/Inspector.tsx`: single and bulk editing.
- `components/PreviewDialog.tsx`: before and after trees, change list, notes, two-step confirm.
- `components/BackupsView.tsx`, `SettingsDialog.tsx`, `Setup.tsx`, `DuplicatesView.tsx`.
- `search.ts`: every word must match a field, with music-production synonyms.

Thumbnails are read from the database on demand and cached in memory. Placeholders are clearly generic (category icon and initials) and say so on hover.

## Data locations

`%LOCALAPPDATA%\CtrlRoom\`

- `ctrlroom.sqlite` database
- `Backups\` (configurable)
- `Transactions\` journals
- `Logs\ctrlroom.log`
- `Artwork\` your own images
- `Hidden entries\` (reserved for hidden duplicates)
- `user-rules.json` your own classification rules (optional)
