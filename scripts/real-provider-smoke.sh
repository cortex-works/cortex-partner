#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-false}" != "true" && "${CORTEX_ENABLE_OLLAMA:-false}" != "true" ]]; then
    echo "SKIP: real provider smoke disabled"
    exit 0
fi

echo "=== Real Provider Smoke Test ==="

cargo build --release --bin cortex >/dev/null

BIN="$(pwd)/target/release/cortex"
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR"

RUN_OUTPUT=$($BIN run --provider-mode real --tool worker.answer_simple --text "tiny smoke" 2>&1)
echo "$RUN_OUTPUT"

PROVIDER=$(echo "$RUN_OUTPUT" | sed -n 's/^Provider: //p' | head -n 1)
MODEL=$(echo "$RUN_OUTPUT" | sed -n 's/^Model: //p' | head -n 1)
LATENCY_MS=$(echo "$RUN_OUTPUT" | sed -n 's/^LatencyMs: //p' | head -n 1)
RESULT_TEXT=$(echo "$RUN_OUTPUT" | sed -n 's/^Result: //p' | head -n 1)

if [ -z "${PROVIDER:-}" ]; then
    echo "FAIL: provider missing from run output"
    exit 1
fi
if [ -z "${MODEL:-}" ]; then
    echo "FAIL: model missing from run output"
    exit 1
fi
if [ -z "${LATENCY_MS:-}" ]; then
    echo "FAIL: latency missing from run output"
    exit 1
fi
if [ -z "${RESULT_TEXT:-}" ]; then
    echo "FAIL: run result missing from output"
    exit 1
fi

echo "provider=$PROVIDER"
echo "model=$MODEL"
echo "latency_ms=$LATENCY_MS"

echo "=== Real provider smoke test passed ==="
