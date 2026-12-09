# CtrlRoom: project instructions

Persistent summary of the specification. Read this before changing anything.

## Who it is for

A music producer (not a developer) using FL Studio on Windows 10/11 (and Mac since 0.1.6). Talk in plain, short English. No jargon in user-facing text. Build things for them. Never ask them to edit code.

## What it is

A standalone Windows and macOS desktop app that scans, identifies, categorizes and physically reorganizes FL Studio's native Plugin database folders (Effects and Generators), so the organization shows inside FL Studio. Plus a Maschine/Komplete Kontrol-inspired visual browser (no NI branding or assets).

Stack: Tauri 2, React, TypeScript, Rust, SQLite, Tailwind 4, Lucide icons, NSIS installer. Local only. No paid services, accounts or cloud AI.

## Hard safety rules

- Never move, delete or modify VST/VST3/CLAP binaries, licenses, DLLs or FL Studio executables.
- Never write to `Plugin database/Installed`. It is a read-only inventory.
- Never change the user's real FL Studio database without explicit approval. Real database work order: read-only scan, show preview, get confirmation, apply with backup.
- Every filesystem change goes through `crates/ctrlroom-core/src/txn.rs` (backup, stage, journaled swap, validate, rollback). No other code path moves files.
- Never overwrite files. Collisions are renamed with " (2)" and reported, or block.
- Never execute plugin binaries to identify them. Never invent metadata. Unknown stays unknown.
- Never delete backups automatically. Never delete duplicates.
- Do not claim multi-folder operations are atomic.
- Apply only while FL Studio is closed.

## FL Studio facts (verified against Image-Line manual and community tools, 2026-12)

- Default location: `%USERPROFILE%\Documents\Image-Line\FL Studio\Presets\Plugin database`. The User data folder can be moved (F10 > File settings) and Documents can be redirected by OneDrive.
- `Effects/` and `Generators/` hold favorites (`.fst` preset, optional `.nfo`, optional `.png`/`.bmp` thumbnail). Users may create sub folders. The manual says it is a normal folder you can reorganize with any file manager.
- `Installed/<Effects|Generators>/<VST|VST3|CLAP|Fruity|New>/<name>.nfo` lists installed plugins. Keys include `ps_name`, `ps_file_vendorname_0`, `ps_file_type_0`. `New` duplicates other folders. `VerifiedIDs.nfo` is not a plugin.
- Verified on the user's PC (2026-12-03, read only): `.nfo` files in Effects/Generators only hold `Bitmap=<name>.png`. Real metadata is in the `.fst`: event 201 internal name (UTF-16, "Fruity Wrapper" for third party), 203 display name, 213 wrapper data with `u32 id + u64 len + UTF-8` fields 0x36 plugin name, 0x37 plugin path, 0x38 vendor. FL 25 files add events of unknown size, so `fst.rs` falls back to scanning. See `crates/ctrlroom-core/src/fst.rs`.
- FL Studio makes its own folders from the plugin type: `Fx`, `Fx-EQ`, `Fx-Dynamics-EQ`, `Instrument-Synth`, `New`. They are hints, not user choices.
- Still to verify: that the plugin picker and menus show sub folders after restart.

## User's own conventions

Their favorites use CATEGORY prefixes: COMP, DELAY, EQ, FX, LIMITER, MASTER, REVERB, STRIP, VOX (see `rules/favorites.json`). The prefix is the strongest automatic evidence after their own corrections. STRIP maps to "Channel Strips" and VOX to "Vocal Processing" (added to the default categories for them).

## Organization

- Modes: Category, Manufacturer, Hybrid (category/maker, the default since 0.1.1 because the user chose numbered folders with icons and makers inside), Custom.
- Folder names: `01 - 🎛️ EQ` (numbers and icons, both optional). Folders named FAVORITES (any icon) are kept as they are (`keep_folders`).
- Classification order: user correction > name prefix > user's own folder (icons and numbers ignored) > bundled rule > FL auto folder > keyword. A copy of a plugin the user already filed borrows that category.
- Default effect folders `01 - EQ` ... `15 - Channel Strips`, `99 - Uncategorized`. Generator folders `01 - Synthesizers` ... `10 - Instrument Suites`. Only non-empty folders unless the user asks.
- Subcategories are tags by default, optional sub folders.
- User corrections are stored by entry id and always win, across rescans and mode changes.

## Priorities

0.1 (done in code): detection, inventory, classification, gallery/list, search, editing, plan, preview, backup, staged apply, rollback, undo, restore, recovery, Windows installer.
0.2: better makers, drag and drop (done), bulk edit (done), tags, collections (basic done), duplicate review with hide, artwork.
0.3: bigger rule library, natural language search, optional AI, new plugin detection (basic done), layout profiles (basic done).
0.4: floating window, shortcuts, plugin loading experiments, presets, chains. Do not promise direct VST loading.

## Working rules

- Engine first, tested on synthetic data (`synth.rs`), then interface.
- Run `cargo test -p ctrlroom-core` after engine changes. Keep the 35 tests green and add tests for new cases.
- Keep user docs (`docs/USER_GUIDE.md`) separate from developer docs.
- Builds: GitHub Actions `.github/workflows/build.yml` makes the Windows installer and the Mac app (universal, ad-hoc signed, not notarized: no Apple developer account). Linux cross-build with mingw for quick Windows checks.
- Updates: bump the version, push, wait for the build, then `scripts/publish-update.sh "notes"` copies signed files to the public CtrlRoom-updates repo. latest.json lists Windows and Mac.

## Other DAWs (since 2026-12-09)

- `daw.rs` names the program (FL Studio, Pro Tools, Reason). `plugin_files.rs` is a shared read-only scanner of installed plugin bundles (VST3 moduleinfo.json, Info.plist). Never opens binaries.
- Reason: `src/reason/`. Reason has no plugin folders. It organizes devices with Categories and Tags (Favorite, Hidden, custom) in `Music/Reason Studios/Metadata/rs_user_device_metadata.json` (Reason 13.1+). Its format is undocumented, so writing it stays off until a real copy is read (read only, `ctrlroom-cli reason`) and the format confirmed. Ids are `rs:<kind>:<name>`. VST3 and VST2 copies merge into one device. Rack Extensions are not scanned yet (on-disk format unverified).
- Pro Tools: `src/protools/`. Pro Tools has no user folders in its plugin menu (only Flat, Category, Manufacturer, Category and Manufacturer, from data compiled into each plugin). So CtrlRoom is a browser there and changes nothing. Reads `.aaxplugin` bundles under `Common Files\Avid\Audio\Plug-Ins` (Mac `/Library/Application Support/Avid/Audio/Plug-Ins`), sub folders too, plus `Plug-Ins (Unused)` (plugins turned off). Facts from `Contents/Info.plist` and, on Windows, the version block in `Contents/x64/<name>.aaxplugin` read as bytes (CompanyName). Never move bundles (they are binaries). Favorites file format is undocumented: do not write it. Ids are `pt:<kind>:<name>`. Waves shells list as one item.
- Engine: `Engine::open_for(paths, host, daw)`, `Engine::paths_for(base, daw)` gives each program its own data folder. plan/apply/undo/restore/backups refuse unless FL Studio. App remembers the program in `current-program.txt`; `set_daw` command reopens the engine.
