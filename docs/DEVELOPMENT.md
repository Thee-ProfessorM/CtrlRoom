# Development guide

This is for developers. Users should read USER_GUIDE.md.

## Requirements

- Rust (stable, 1.80 or newer)
- Node.js 20 or newer
- Windows: Microsoft C++ Build Tools and WebView2 (preinstalled on Windows 10/11)
- Linux (engine work only): nothing extra. The desktop shell needs webkit2gtk to run on Linux.

## Layout

```
crates/ctrlroom-core/   engine (all filesystem logic) + tests
crates/ctrlroom-cli/    developer command line
src-tauri/              Tauri desktop shell (commands)
src/                    React + TypeScript interface
rules/                  bundled classification rules (JSON)
testdata/               generated synthetic plugin database (sample)
docs/                   documentation
scripts/                build scripts
```

## Common commands

```
npm install
cargo test -p ctrlroom-core          # engine tests (35)
npm run typecheck                    # interface type check
npm run tauri dev                    # run the app (Windows)
npm run tauri build                  # installer: target/release/bundle/nsis/
```

Windows build script: `scripts\build-windows.ps1`.

Cross-build from Linux (unsigned, for testing):

```
sudo apt install mingw-w64 nsis
rustup target add x86_64-pc-windows-gnu
npx tauri build --target x86_64-pc-windows-gnu
```

CI: `.github/workflows/windows.yml` runs the engine tests on real Windows and builds the installer on every push to `main`. Download it from the run's Artifacts.

## Synthetic database

```
cargo run -p ctrlroom-cli -- synth /tmp/fake-db 0       # or a number for extra generated entries
cargo run -p ctrlroom-cli -- dump  /tmp/fake-db /tmp/ctrlroom-data
```

It mirrors FL Studio's layout and includes: the user's 30 prefixed favorites, nested old folders, duplicate names, case-only collisions, missing thumbnails and `.nfo`, `.nfo` without `.fst`, unknown companion files, `desktop.ini`, non-ASCII names, a read-only file, long names, VST2/VST3 variants, Installed `New` folder and `VerifiedIDs.nfo`.

## Test coverage (crates/ctrlroom-core/tests/engine_tests.rs)

Nested folders, duplicate file names, case-insensitive collisions, missing thumbnails and metadata, unknown file types, invalid and reserved category names, path traversal, non-ASCII names, long paths, locked files (simulated as a failing rename), insufficient disk space, failed backups, failures at every transaction step, interrupted transactions (simulated power cut) and recovery, rollback, undo, backup restoration, OneDrive and redirected Documents, read-only files, symlinks and linked tree folders, a 3000-entry library, Installed preserved, repeated runs, category changes after organizing, new plugins and preserved corrections, collections and profiles.

Fault injection lives in `txn::Faults`. It is test-only and defaults to off.

## Rules

- `rules/categories.json`: categories, numbering, prefixes, keywords, vendor name clean-up.
- `rules/plugins.json`: known plugins. Patterns are matched against the name with spaces and punctuation removed. Longest match wins. Do not add a manufacturer unless certain. FL Studio's scan data always overrides it.
- `rules/favorites.json`: default favorites.
- Users can add `%LOCALAPPDATA%\CtrlRoom\user-rules.json` in the same format as plugins.json. It is checked first.

## Safety rules for contributors

- Never write inside `Installed`.
- Never overwrite a file. Collisions get a new name or block.
- Every change goes through `txn::run`. Do not add another code path that moves files.
- Do not test against a real FL Studio database without the user's approval and a verified backup.
