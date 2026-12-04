"""Write latest.json for CtrlRoom's in-app updater.

Usage: python scripts/update_manifest.py <nsis bundle dir> [notes]
Reads the version from src-tauri/tauri.conf.json and the signature from the .sig file.
The download link points at the public updates repo, a plain file in the repo (scripts/publish-update.sh).
"""
import datetime
import json
import pathlib
import sys

UPDATES_REPO = "Thee-ProfessorM/CtrlRoom-updates"

bundle = pathlib.Path(sys.argv[1])
notes = sys.argv[2] if len(sys.argv) > 2 else "Bug fixes and improvements."
version = json.loads(pathlib.Path("src-tauri/tauri.conf.json").read_text(encoding="utf-8"))["version"]
exe = f"CtrlRoom_{version}_x64-setup.exe"
sig = (bundle / f"{exe}.sig").read_text().strip()
entry = {"signature": sig, "url": f"https://raw.githubusercontent.com/{UPDATES_REPO}/main/releases/{exe}"}
print(json.dumps({
    "version": version,
    "notes": notes,
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"windows-x86_64": entry, "windows-x86_64-nsis": entry},
}, indent=2))
