# CtrlRoom User Guide

CtrlRoom sorts your FL Studio plugins into neat folders. The folders show up inside FL Studio, in the Browser and in the plugin menus.

You do not need to know anything about code to use it.

## What CtrlRoom changes, and what it never touches

CtrlRoom only moves the small "favorite" files that FL Studio keeps for each plugin. These live in two folders:

- Plugin database > Effects
- Plugin database > Generators

CtrlRoom never touches:

- Your plugins themselves (VST, VST3 and CLAP files)
- Your plugin licenses
- FL Studio itself
- The Plugin database > Installed folder (FL Studio's own list of what is installed)
- Your projects

Before every change, CtrlRoom makes a full backup and checks it. You can undo any change with one click.

## Install

1. Run the file `CtrlRoom_0.1.0_x64-setup.exe`.
2. Windows may show a blue "Windows protected your PC" box, because the app is new and not signed. Click "More info", then "Run anyway".
3. Follow the steps. CtrlRoom installs for your Windows user only. It does not need admin rights.
4. Open CtrlRoom from the Start menu.

If your computer does not have Microsoft Edge WebView2 (almost all Windows 10 and 11 computers do), the installer downloads it for you.

## Install on a Mac

Open CtrlRoom_x.y.z_universal.dmg and drag CtrlRoom into Applications. The first time, macOS may say it can't check the app, because CtrlRoom isn't registered with Apple. Open System Settings, go to Privacy & Security, scroll down and click Open Anyway next to CtrlRoom. You only do this once. Updates after that install with Update now.

On a Mac, CtrlRoom looks for FL Studio's plugin database in Documents, Image-Line, FL Studio, Presets, Plugin database, and for songs in Documents, Image-Line, FL Studio, Projects.

## First launch

1. CtrlRoom looks for your FL Studio plugin database. It checks your Documents folder, OneDrive and FL Studio's own settings.
2. Click the one it finds. If it finds none, click "Choose folder" and pick the folder called "Plugin database". It is usually in Documents > Image-Line > FL Studio > Presets.
3. CtrlRoom reads your plugins. This only reads. Nothing changes.

## Find your way around

- Top bar: search, Scan Library, Auto-Organize, Preview Changes, Apply to FL Studio, Settings.
- Left side: All Plugins, Favorites, Recently Added, Uncategorized, Instruments, Effects, Possible Duplicates, Backups, and lists of categories, manufacturers and collections.
- Middle: your plugins as cards. Switch to a list with the buttons at the top right.
- Right side: details of the plugin you clicked. Change its category, maker, tags and notes here.
- Bottom bar: totals, pending changes, last scan time and which database is connected.

Each card shows how sure CtrlRoom is:

- Sure (green): known plugin or your own name prefix.
- Likely (yellow): a good guess.
- Guess (red) or Uncategorized: please check these.
- Edited (orange): you set it yourself.

## Your name prefixes

You already name favorites like "COMP The Glue" and "EQ Pro-Q 4". CtrlRoom reads that first word and uses it as the category:

- COMP goes to Dynamics
- DELAY goes to Delay
- EQ goes to EQ
- FX goes to Creative FX
- LIMITER goes to Mastering (Limiter)
- MASTER goes to Mastering
- REVERB goes to Reverb
- STRIP goes to Channel Strips
- VOX goes to Vocal Processing

Your prefix always wins over CtrlRoom's own guess. If you want the prefix gone once the plugin sits in a category folder, turn on "Remove name prefixes" in Settings.

## Fix a category

1. Click a plugin.
2. On the right, pick a new Category. Or type a new one with "New category...".
3. Change the Manufacturer or Subcategory if needed.

To change many at once, hold Ctrl and click several plugins (or Shift-click a range, or press Ctrl+A). Then edit them together on the right.

You can also drag plugins onto a category, manufacturer or collection on the left.

Your corrections are saved and always win. They stay when you scan again. "Restore automatic classification" undoes your correction.

## Unknown plugins

When a plugin has no category, click Look up unknown above the list. CtrlRoom searches the web for each one's name and suggests a category, with a short quote from what it found. Check the ones that look right, change any you disagree with, then click Use checked categories. They become pending changes. Nothing moves in FL Studio until you Preview and Apply.

## Plugins you don't use

Click Not Used Lately in the sidebar, then Read my projects. CtrlRoom reads your FL Studio project files and notes the newest song each plugin is in. It looks in FL Studio's Projects folder. If you keep songs somewhere else, click Choose folders. Your projects are only read, never changed.

Pick a time, like 6 months, to see what you haven't used since. Check the ones you want gone and click Remove from FL Studio. They show as pending changes. When you Preview and Apply, CtrlRoom takes them out of FL Studio's plugin lists and keeps a copy. Your actual plugins stay installed. To bring one back, use Undo or restore that day's backup.

## Duplicates

Possible Duplicates lists plugins that look alike. A star marks the copy CtrlRoom suggests keeping: the one you used most recently, then the one with a category, then VST3. Click Keep one, remove the rest for a group, or Remove all extra copies for every exact copy. Nothing leaves FL Studio until you Preview and Apply.

## Updates

CtrlRoom checks for a new version each time it opens. When one is ready, a bar at the top says so. Click Update now. CtrlRoom downloads it, checks its signature, installs it and opens again. Your settings, pictures and backups stay. You can also check in Settings, under Updates.

## Plugin pictures

Each plugin shows a picture when CtrlRoom can find one. It uses, in order: a picture you chose, FL Studio's own thumbnail, then the picture a VST3 plugin ships with.

To fill in the rest, click Find pictures above the list. CtrlRoom goes through the plugins with no picture, one at a time. It searches the web for the plugin's name and shows what it finds. Click the right picture to save it, or click Skip. You can change the search words and search again. To redo one plugin, select it and click Find a picture online in the side panel.

Pictures are saved in CtrlRoom's own folder. Your plugins and FL Studio folders are not touched.

## Sort and filter the list

In list view, click a column name to sort by it. Click it again to flip the order. At the bottom of the window, click Matching, Pending changes or Uncategorized to show only those plugins. Click Matching to show everything again.

## Search

Type anything. Every word must match. Examples:

- FabFilter EQ
- FET compressor
- tape saturation
- vocal reverb
- wavetable synth

Press Ctrl+F to jump to the search box.

## Apply the new folders to FL Studio

1. Save your work and close FL Studio.
2. Click Preview Changes. You see your folders now (left) and after (right). The Changes tab lists every move. Nothing has changed yet.
3. Click "Apply to FL Studio...". Tick "FL Studio is closed" and click "Back up and apply".
4. CtrlRoom backs up, builds the new folders, swaps them in, and checks every file. If anything goes wrong, your old folders go straight back.
5. Open FL Studio. Your new folders appear in the Browser under Plugin database and in the plugin menus.

## Change your mind

Go to Backups on the left and click "Undo last organization". Your folders go back to how they were before the last change.

You can also pick any backup and click Restore. CtrlRoom backs up your current folders first, so you never lose anything.

## New plugins

When you install new plugins and add them in FL Studio's Plugin Manager, open CtrlRoom and click Scan Library. New entries appear in Recently Added with a "New" badge, already sorted. Check them, then Preview and Apply.

## Pro Tools

Pick Pro Tools in the box at the top left. CtrlRoom finds your plugins in the Avid Plug-Ins folder.

- Pro Tools does not let anyone add their own folders to its plugin menu. It only sorts by type or by maker.
- So in Pro Tools mode CtrlRoom is a browser. You sort, star, tag and search your plugins here.
- CtrlRoom never changes anything in Pro Tools. There is no Apply button in this mode.
- Tip: in Pro Tools, go to Setup > Preferences > Display and set "Organize Plug-in Menus By" to Category and Manufacturer.
- Your FL Studio sorting and your Pro Tools sorting are kept apart.

## Settings

- How to organize: Category (default), Manufacturer, Hybrid (category then maker) or Custom (your own folders).
- Number the category folders: keeps the order, like "01 - EQ".
- Remove name prefixes: turns "COMP The Glue" into "The Glue" inside the Dynamics folder.
- Add subcategory folders: for example Dynamics > FET.
- Categories: rename them, renumber them or add your own.
- Layout profiles: save a setup under a name and load it later.
- Backups: choose where backups are kept.

Changing settings only changes the preview. Your FL Studio folders change only when you apply.

## If something goes wrong

- "FL Studio is running": close FL Studio, including any open plugin windows, and try again.
- "Not enough disk space": free some space. CtrlRoom needs room for a backup.
- "Your plugin database changed since the preview": FL Studio or another program changed it. Click Scan Library, then Preview again.
- "CtrlRoom was interrupted" at start: click "Recover now". CtrlRoom puts your original folders back.

Your backups live in `%LOCALAPPDATA%\CtrlRoom\Backups` unless you chose another folder.
