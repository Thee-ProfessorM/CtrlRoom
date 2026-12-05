#!/usr/bin/env bash
# Publish a CtrlRoom update so "Update now" in the app finds it.
#
# 1. Bump the version (src-tauri/tauri.conf.json, package.json, Cargo.toml) and push to main.
# 2. The "Windows and Mac build" workflow signs the installer with the TAURI_SIGNING_PRIVATE_KEY
#    secret and force-pushes the signed files to the private branch "update-out".
# 3. Run: scripts/publish-update.sh "Short notes for the user"
#
# This copies the installer, its signature and latest.json into the public repo
# Thee-ProfessorM/CtrlRoom-updates (plain files, no releases). The app reads
# https://raw.githubusercontent.com/Thee-ProfessorM/CtrlRoom-updates/main/latest.json
# Source code stays private.
set -euo pipefail
cd "$(dirname "$0")/.."

NOTES="${1:-Bug fixes and improvements.}"
UPDATES_DIR="${UPDATES_DIR:-$(cd .. && pwd)/ctrlroom-updates}"
WANT=$(python3 -c 'import json;print(json.load(open("src-tauri/tauri.conf.json"))["version"])')

WORK=$(mktemp -d)
git fetch -q --depth 1 origin update-out
git --work-tree="$WORK" checkout FETCH_HEAD -- .
git reset -q
VERSION=$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))["version"])' "$WORK/latest.json")
[ "$VERSION" = "$WANT" ] || { echo "update-out has $VERSION, expected $WANT. Wait for the Windows build."; exit 1; }

[ -d "$UPDATES_DIR/.git" ] || git clone -q https://github.com/Thee-ProfessorM/ctrlroom-updates "$UPDATES_DIR"
git -C "$UPDATES_DIR" pull -q --ff-only || true
mkdir -p "$UPDATES_DIR/releases"
# Installers and update files for every system the build produced (Windows .exe, Mac .dmg and .app.tar.gz).
find "$WORK" -maxdepth 1 -type f \( -name "*${VERSION}*" -o -name "*.dmg" \) ! -name latest.json -exec cp {} "$UPDATES_DIR/releases/" \;
python3 - "$WORK/latest.json" "$NOTES" > "$UPDATES_DIR/latest.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1])); d["notes"] = sys.argv[2]
print(json.dumps(d, indent=2))
PY
git -C "$UPDATES_DIR" add -A
git -C "$UPDATES_DIR" commit -q -m "CtrlRoom $VERSION"
git -C "$UPDATES_DIR" push -q origin main
echo "Published CtrlRoom $VERSION"
