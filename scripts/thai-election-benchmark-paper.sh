#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

source "$ROOT/scripts/proof-bootstrap.sh"
resolve_cortex_bin "$ROOT"

if ! command -v node >/dev/null 2>&1; then
  echo "node is required to generate the Thai election benchmark outputs" >&2
  exit 1
fi

NODE_CORTEX_BIN="${CORTEX_BIN_RESOLVED:-${CORTEX_BIN:-}}"

node benchmarks/thai-election-2026/src/report-markdown.mjs --write
CORTEX_BIN="$NODE_CORTEX_BIN" node benchmarks/thai-election-2026/src/session-paper.mjs --write