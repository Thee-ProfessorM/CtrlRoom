# Known limitations (v0.1.1)

- A read-only check against a real FL Studio database was done on 2026-12-03 (590 entries, no blockers). Applying to a real database has not been done yet. The first apply must be supervised: preview, then apply with a fresh backup. See "Real-world verification" below.
- Copies of the same plugin in two folders end up side by side, the second one named "(2)". Use Duplicates to hide the copies you do not need before applying.
- Plugins CtrlRoom does not know and that sit outside your own folders go to Uncategorized. Drag them onto a category.
- FL Studio picks up folder changes when it starts. If it was open, restart it. CtrlRoom refuses to apply while FL Studio runs.
- Only folders and file names change. CtrlRoom never edits `.fst` or `.nfo` contents.
- The Windows build is not code-signed. Windows SmartScreen shows a warning the first time.
- Hiding duplicates from FL Studio menus is not in the interface yet. Duplicates are reported for review. You can move unwanted ones into a category of your own, such as "Duplicates". Nothing is ever deleted.
- Paths longer than 259 characters are blocked, because FL Studio may not open them. Turn off numbering or use shorter category names if you hit this.
- Empty folders inside Effects and Generators are not carried over (they would show as empty menus). Backups keep them, so a restore brings them back.
- Locked files (for example a preset open in another program) make the folder swap fail. CtrlRoom then restores your originals and tells you. Close the other program and try again.
- Background folder watching and automatic apply are not included. New plugins are found when you click Scan Library. Changes always need your approval.
- Bundled plugin knowledge covers about 200 common plugins. Manufacturer always comes from FL Studio's own scan data first. A few of your favorites (for example ICONS, TONEFLX, The Fixers, Xvox Pro, Uni-L, Bass XXL) have no maker in the bundled rules on purpose. FL Studio's scan data fills it in on your machine.
- Not included yet (later versions): always-on-top window, keyboard shortcut editor, direct plugin loading, preset browsing, effect chains, optional AI classification.

## Real-world verification checklist

Do this with CtrlRoom on the Windows PC, once:

1. Install and open CtrlRoom. Confirm it finds the database.
2. Confirm your favorites appear with correct categories and makers.
3. Open Preview. Check the "After" tree.
4. Close FL Studio. Apply.
5. Open FL Studio. Check: the Browser shows the new folders under Plugin database. The plugin picker and the mixer "Select" menus show the new folders. Load three plugins from the new folders (one generator, two effects). Load a project that uses them.
6. In CtrlRoom, Backups > Undo last organization. Open FL Studio. Confirm the old layout is back.
