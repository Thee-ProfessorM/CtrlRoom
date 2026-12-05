"""Write latest.json for CtrlRoom's in-app updater (Windows and Mac).

Usage: python scripts/update_manifest.py <folder with signed files> [notes]
Looks for CtrlRoom_<version>_x64-setup.exe(.sig) and CtrlRoom.app.tar.gz(.sig) or
CtrlRoom_<version>_universal.app.tar.gz(.sig). Version comes from src-tauri/tauri.conf.json.
Download links point at plain files in the public CtrlRoom-updates repo.
"""
import datetime
import json
import pathlib
import sys

UPDATES_REPO = "Thee-ProfessorM/CtrlRoom-updates"
BASE = f"https://raw.githubusercontent.com/{UPDATES_REPO}/main/releases"

folder = pathlib.Path(sys.argv[1])
notes = sys.argv[2] if len(sys.argv) > 2 else "Bug fixes and improvements."
version = json.loads(pathlib.Path("src-tauri/tauri.conf.json").read_text(encoding="utf-8"))["version"]

platforms = {}
exe = f"CtrlRoom_{version}_x64-setup.exe"
if (folder / f"{exe}.sig").exists():
    e = {"signature": (folder / f"{exe}.sig").read_text().strip(), "url": f"{BASE}/{exe}"}
    platforms["windows-x86_64"] = e
    platforms["windows-x86_64-nsis"] = e

mac = f"CtrlRoom_{version}_universal.app.tar.gz"
if (folder / "CtrlRoom.app.tar.gz").exists() and not (folder / mac).exists():
    (folder / "CtrlRoom.app.tar.gz").rename(folder / mac)
    (folder / "CtrlRoom.app.tar.gz.sig").rename(folder / f"{mac}.sig")
if (folder / f"{mac}.sig").exists():
    e = {"signature": (folder / f"{mac}.sig").read_text().strip(), "url": f"{BASE}/{mac}"}
    for key in ("darwin-aarch64", "darwin-x86_64", "darwin-aarch64-app", "darwin-x86_64-app"):
        platforms[key] = e

if not platforms:
    sys.exit("No signed update files found")
print(json.dumps({
    "version": version,
    "notes": notes,
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": platforms,
}, indent=2))
