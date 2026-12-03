# CtrlRoom

CtrlRoom organizes your FL Studio plugins into clean category folders, right inside FL Studio's own Plugin database. It shows your collection as a visual gallery, lets you fix anything it got wrong, previews every change, backs everything up first and lets you undo with one click.

Windows 10 and 11, 64-bit. Runs offline. No account.

## For users

- Read the [User Guide](docs/USER_GUIDE.md).
- Install with `CtrlRoom_0.1.0_x64-setup.exe` (from the latest GitHub Actions run, under Artifacts, or from the release).
- Backups and undo: [Backup and recovery](docs/BACKUP_AND_RECOVERY.md).
- What it can't do yet: [Known limitations](docs/KNOWN_LIMITATIONS.md).

## What it does

1. Finds your FL Studio plugin database (Documents, OneDrive or FL Studio's settings).
2. Reads your effects and instruments. Read only.
3. Identifies each one: your own name prefixes (COMP, EQ, REVERB...), FL Studio's scan data, a bundled library of about 200 plugins, existing folders and keywords.
4. Shows them as cards with artwork from FL Studio.
5. Lets you correct categories and makers, one at a time or in bulk, or by drag and drop.
6. Previews the exact new folder layout.
7. Backs up and checks the backup.
8. Rebuilds the Effects and Generators folders safely, checks every file, and rolls back on any problem.
9. FL Studio shows the new folders next time it starts.

It never touches your plugins, licenses, FL Studio itself, or FL Studio's Installed list.

## For developers

- [Development guide](docs/DEVELOPMENT.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Database schema](docs/DATABASE.md)
- [Changelog](CHANGELOG.md)
- Project instructions for Claude Code: [CLAUDE.md](CLAUDE.md)

```
npm install
cargo test -p ctrlroom-core
npm run tauri build
```
