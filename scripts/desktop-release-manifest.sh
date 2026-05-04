#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_DESKTOP_RELEASE_MANIFEST:-false}" != "true" ]]; then
    echo "SKIP: desktop release manifest disabled"
    exit 0
fi

ARTIFACT_DIR="${CORTEX_DESKTOP_ARTIFACT_DIR:-$(pwd)/apps/desktop/src-tauri/target/release/bundle}"
MANIFEST_OUT="${CORTEX_DESKTOP_RELEASE_MANIFEST_OUT:-${ARTIFACT_DIR}/release-manifest.json}"
STRICT_MISSING_DIR="${CORTEX_DESKTOP_RELEASE_MANIFEST_STRICT:-false}"

if [[ ! -d "$ARTIFACT_DIR" ]]; then
    if [[ "$STRICT_MISSING_DIR" == "true" ]]; then
        echo "FAIL: artifact directory missing: $ARTIFACT_DIR"
        exit 1
    fi
    echo "SKIP: artifact directory missing: $ARTIFACT_DIR"
    exit 0
fi

if ! command -v shasum >/dev/null 2>&1; then
    echo "FAIL: shasum command is required"
    exit 1
fi

mkdir -p "$(dirname "$MANIFEST_OUT")"

ARTIFACT_DIR_REAL="$(cd "$ARTIFACT_DIR" && pwd)"
NOW_UTC="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"

TMP_LIST="$(mktemp)"
trap 'rm -f "$TMP_LIST"' EXIT

find "$ARTIFACT_DIR_REAL" -type f \
    ! -name ".DS_Store" \
    ! -path "*/__MACOSX/*" \
    ! -path "*/node_modules/*" \
    ! -path "*/target/*" \
    -print | LC_ALL=C sort > "$TMP_LIST"

python3 - "$ARTIFACT_DIR_REAL" "$NOW_UTC" "$TMP_LIST" "$MANIFEST_OUT" <<'PYEOF'
import hashlib
import json
import os
import sys

artifact_dir = sys.argv[1]
created_at = sys.argv[2]
list_path = sys.argv[3]
out_path = sys.argv[4]


def platform_guess(path: str) -> str:
    l = path.lower()
    if l.endswith(".dmg") or ".app" in l:
        return "macos"
    if l.endswith(".msi") or l.endswith(".exe"):
        return "windows"
    if l.endswith(".appimage") or l.endswith(".deb") or l.endswith(".rpm"):
        return "linux"
    return "unknown"


def sha256(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()

entries = []
with open(list_path, "r", encoding="utf-8") as f:
    for line in f:
        p = line.strip()
        if not p:
            continue
        rel = os.path.relpath(p, artifact_dir)
        entries.append(
            {
                "artifact_name": os.path.basename(p),
                "path": rel,
                "size_bytes": os.path.getsize(p),
                "sha256": sha256(p),
                "platform_guess": platform_guess(p),
                "created_at": created_at,
            }
        )

manifest = {
    "manifest_version": 1,
    "artifact_dir": artifact_dir,
    "generated_at": created_at,
    "artifact_count": len(entries),
    "artifacts": entries,
}

with open(out_path, "w", encoding="utf-8") as f:
    json.dump(manifest, f, indent=2)
    f.write("\n")
PYEOF

echo "PASS: desktop release manifest generated"
echo "manifest: $MANIFEST_OUT"
