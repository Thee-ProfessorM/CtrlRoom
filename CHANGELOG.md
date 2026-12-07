# Changelog

## Unreleased

- New look. Calmer grey screens, orange only for Apply and your selection, gallery cards that fill the window, and tags only on plugins that need a look (Likely, Guess, Uncategorized). Bigger small text, clearer buttons, and the Apply button shows how many changes are waiting. Everything works the same.

## 0.1.6 (2026-12-05)

- CtrlRoom for Mac (macOS 11 or newer, Apple Silicon and Intel). Finds FL Studio's plugin database in ~/Documents/Image-Line/FL Studio, understands AU, VST and VST3 plugins from /Library/Audio/Plug-Ins, and updates itself like the Windows version.

## 0.1.5 (2026-12-04)

- Not Used Lately: CtrlRoom reads your FL Studio project files (read only) to see when you last used each plugin. Pick 3 months, 6 months, 1 year, 2 years or never used, check the ones you want gone, and remove them from FL Studio.
- Duplicates: CtrlRoom stars the copy to keep (most recently used, then categorized, then VST3) and removes the rest in one click. "Remove all extra copies" handles every exact copy at once.
- Removing never deletes. Plugins leave FL Studio's folders only after Preview and Apply, and CtrlRoom keeps a copy plus a full backup. Your actual plugin files are never touched.
- New "Last used" sort.

## 0.1.4 (2026-12-04)

- Look up unknown: CtrlRoom searches the web for plugins it doesn't recognize and suggests a category, with a quote from what it found. You check the ones that look right. They become pending changes, so nothing moves until you Preview and Apply.
- First update delivered through the app's "Update now" button.

## 0.1.3 (2026-12-04)

- CtrlRoom can update itself. It checks for a new version when it opens and shows "Update now". Updates are signed, and CtrlRoom refuses one that isn't.

## 0.1.2 (2026-12-04)

Plugin pictures and an easier list.

- Find pictures: like a box art scraper for games. CtrlRoom searches the web for each plugin's name and shows you pictures. Click the right one to save it, or skip. Nothing is saved until you pick. Only the search words leave your PC.
- Pictures that VST3 plugins ship with are now shown on their own. CtrlRoom only reads them.
- Click a column name in the list (Name, Manufacturer, Category, Format, Status) to sort A to Z. Click again for Z to A.
- Click Matching, Pending changes or Uncategorized at the bottom to show only those plugins.

## 0.1.1 (2026-12-03)

Fitted to a real FL Studio database.

- Reads each preset (.fst) for the plugin's real name, maker and type (VST, VST3, CLAP or FL Studio's own). Read only.
- Your own folders count more than CtrlRoom's library. Icons and numbers in folder names are understood ("🧱 COMP" means Dynamics).
- FL Studio's automatic folders (Fx-EQ, Instrument-Synth, New) are used as a hint.
- When the same plugin sits in two places and you filed one copy, the other copy follows your choice.
- Loose thumbnails and .nfo files whose preset sits in another folder now move next to their preset.
- New default layout: numbered folders with icons and makers inside, like "Effects/01 - 🎛️ EQ/FabFilter". Icons can be turned off in Settings.
- A folder called FAVORITES (with or without an icon) is left alone. Can be turned off in Settings.
- Instruments get a Utility category. About 20 more plugins in the bundled library.

## 0.1.0 (2026-12-03)

First working version.

- Finds the FL Studio Plugin database automatically (Documents, OneDrive, FL Studio settings) or by folder picker.
- Reads Effects, Generators and the read-only Installed inventory. Keeps every entry's files together.
- Identifies plugins from your name prefixes, FL Studio's scan data, existing folders, about 200 bundled plugin rules and name keywords. Shows how sure it is and why.
- Your 30 favorites are seeded as default Favorites and rules.
- Gallery and list views, search with music terms, sorting, favorites, tags, notes, collections, custom artwork.
- Bulk editing, drag and drop onto categories, makers and collections.
- Category, Manufacturer, Hybrid and Custom folder modes. Numbering, prefix removal, subcategory folders, editable categories, layout profiles.
- Preview with before and after folder trees and a full change list.
- Safe apply: verified full backup, staged build, journaled swap, full validation, automatic rollback.
- Undo last organization, restore any backup, recovery after interruption.
- Possible duplicate report.
- New plugin detection on rescan with "Recently Added".
- Windows installer (per-user, no admin rights).
