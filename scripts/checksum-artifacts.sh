#!/usr/bin/env bash
set -euo pipefail

OUTPUT_FILE="${CORTEX_ARTIFACT_CHECKSUM_OUTPUT:-SHA256SUMS}"

if [[ $# -lt 1 ]]; then
    echo "Usage: $0 <dir-or-file> [<dir-or-file> ...]"
    exit 1
fi

TMP_LIST="$(mktemp)"
TMP_REL="$(mktemp)"
trap 'rm -f "$TMP_LIST" "$TMP_REL"' EXIT

for input in "$@"; do
    if [[ ! -e "$input" ]]; then
        echo "WARN: input not found, skipping: $input" >&2
        continue
    fi
    if [[ -d "$input" ]]; then
        find "$input" -type f \
            ! -name ".DS_Store" \
            ! -path "*/__MACOSX/*" \
            ! -path "*/node_modules/*" \
            ! -path "*/target/*" \
            -print >> "$TMP_LIST"
    else
        case "$input" in
            *"/.DS_Store"|*"/__MACOSX/"*|*"/node_modules/"*|*"/target/"*)
                ;;
            *)
                printf "%s\n" "$input" >> "$TMP_LIST"
                ;;
        esac
    fi
done

if [[ ! -s "$TMP_LIST" ]]; then
    echo "FAIL: no files to checksum"
    exit 1
fi

python3 - "$TMP_LIST" "$TMP_REL" <<'PYEOF'
import os
import sys

inp = sys.argv[1]
out = sys.argv[2]
paths = []
with open(inp, "r", encoding="utf-8") as f:
    for line in f:
        p = line.strip()
        if not p:
            continue
        paths.append(os.path.realpath(p))

paths = sorted(set(paths), key=lambda p: p.lower())
with open(out, "w", encoding="utf-8") as f:
    for p in paths:
        rel = os.path.relpath(p, os.getcwd())
        f.write(rel + "\n")
PYEOF

if [[ ! -s "$TMP_REL" ]]; then
    echo "FAIL: no eligible files after filtering"
    exit 1
fi

: > "$OUTPUT_FILE"
while IFS= read -r rel; do
    hash="$(shasum -a 256 "$rel" | awk '{print $1}')"
    printf "%s  %s\n" "$hash" "$rel" >> "$OUTPUT_FILE"
done < "$TMP_REL"

echo "PASS: checksums written"
echo "output: $OUTPUT_FILE"
