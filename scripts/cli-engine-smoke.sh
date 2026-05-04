#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_CLI_ENGINE_SMOKE:-false}" != "true" ]]; then
    echo "SKIP: cli-engine smoke disabled"
    exit 0
fi

echo "=== CLI Engine Smoke Test ==="

cargo build --release --bin cortex >/dev/null

BIN="$(pwd)/target/release/cortex"

LIST_OUTPUT="$($BIN cli-engine list 2>&1)"
echo "$LIST_OUTPUT"

for engine in gemini_cli opencode_cli aider_cli; do
    echo "-- probe: $engine"
    PROBE_OUTPUT="$($BIN cli-engine probe "$engine" 2>&1 || true)"
    echo "$PROBE_OUTPUT"
done

if [[ "${CORTEX_RUN_CLI_ENGINE_PROMPT:-false}" == "true" ]]; then
    echo "SKIP: prompt execution path is not enabled in this groundwork phase"
fi

echo "=== CLI engine smoke test passed ==="
