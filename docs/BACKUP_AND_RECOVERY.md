# Backup and recovery

## When backups happen

- Before every Apply, Undo and Restore. Automatic. If the backup fails its check, nothing is changed.
- When you click "Back up now" in Backups.

## What a backup contains

The whole Plugin database folder: Effects, Generators and Installed. Every file is copied byte for byte. A `manifest.json` lists every file with its size and SHA-256 hash. After copying, CtrlRoom reads every copy back and compares hashes. A backup that does not match is deleted and the operation stops.

Location: `%LOCALAPPDATA%\CtrlRoom\Backups\<date>_<code>\`. Change it in Settings. Backups are never deleted automatically.

## Undo last organization

Restores the backup taken right before the most recent change. A new backup of the current state is taken first, so Undo can itself be undone.

## Restore any backup

Backups > Restore. Your Effects and Generators folders become exactly what the backup holds. Installed is never written, even during restore.

## If something fails during Apply

CtrlRoom keeps a step-by-step journal in `%LOCALAPPDATA%\CtrlRoom\Transactions\`. If a step fails (a locked file, a full disk, a failed check), it moves your original folders back right away and tells you. The backup stays.

## If the computer crashes during Apply

On the next start, CtrlRoom shows "CtrlRoom was interrupted". Click "Recover now".

- If the swap had not finished, your original folders are put back.
- If it had finished and passed its checks, CtrlRoom just removes leftover work folders.

Work folders are named `.ctrlroom-staging-...` and `.ctrlroom-previous-...` and sit next to the Plugin database (in the Presets folder) during an apply. They are removed afterwards.

## Manual recovery (last resort)

If CtrlRoom itself will not start:

1. Close FL Studio.
2. Open `%LOCALAPPDATA%\CtrlRoom\Backups\`, pick the newest folder, open `Plugin database`.
3. Copy its `Effects` and `Generators` folders over the ones in Documents > Image-Line > FL Studio > Presets > Plugin database (rename the current ones first if you want to keep them).
4. If you see `.ctrlroom-previous-...` in the Presets folder, it holds your original Effects and Generators from the interrupted run.

## Logs

`%LOCALAPPDATA%\CtrlRoom\Logs\ctrlroom.log` records every scan, apply, undo, restore and deleted backup.
