#!/usr/bin/env bash
# Publish a CtrlRoom update so "Check for updates" in the app finds it.
#
# 1. Bump the version (src-tauri/tauri.conf.json, package.json, Cargo.toml) and push to main.
# 2. Wait for the "Windows build" run to pass. It signs the installer with the
#    TAURI_SIGNING_PRIVATE_KEY secret and uploads the "CtrlRoom-update" files.
# 3. Run: scripts/publish-update.sh <run id> "Short notes for the user"
#
# This copies those files into a release on the public repo CtrlRoom-updates.
# The source code stays private. Only the installer, its signature and latest.json go public.
set -euo pipefail
cd "$(dirname "$0")/.."

SRC_REPO="Thee-ProfessorM/CtrlRoom"
UPDATES_REPO="Thee-ProfessorM/CtrlRoom-updates"
RUN="${1:?run id of a passing Windows build}"
NOTES="${2:-Bug fixes and improvements.}"

WORK=$(mktemp -d)
AID=$(gh api "repos/$SRC_REPO/actions/runs/$RUN/artifacts" --jq '.artifacts[] | select(.name=="CtrlRoom-update") | .id')
[ -n "$AID" ] || { echo "No CtrlRoom-update files in run $RUN. Is the signing key secret set?"; exit 1; }
gh api "repos/$SRC_REPO/actions/artifacts/$AID/zip" > "$WORK/update.zip"
python3 -c "import zipfile,sys;zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])" "$WORK/update.zip" "$WORK"

# Put the notes into latest.json.
python3 - "$WORK/latest.json" "$NOTES" <<'PY'
import json, sys
p, notes = sys.argv[1:]
d = json.load(open(p)); d["notes"] = notes
json.dump(d, open(p, "w"), indent=2)
PY
VERSION=$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))["version"])' "$WORK/latest.json")
EXE="CtrlRoom_${VERSION}_x64-setup.exe"
for f in "$EXE" "$EXE.sig" latest.json; do [ -f "$WORK/$f" ] || { echo "Missing $f"; exit 1; }; done

RID=$(gh api -X POST "repos/$UPDATES_REPO/releases" -f tag_name="v$VERSION" -f name="CtrlRoom $VERSION" -f body="$NOTES" --jq .id)
for f in "$EXE" "$EXE.sig" latest.json; do
  gh api -X POST "https://uploads.github.com/repos/$UPDATES_REPO/releases/$RID/assets?name=$f" \
    -H "Content-Type: application/octet-stream" --input "$WORK/$f" --jq .browser_download_url
done
echo "Published CtrlRoom $VERSION"
