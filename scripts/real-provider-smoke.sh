#!/usr/bin/env bash
set -euo pipefail

redact_output() {
    sed -E \
        -e 's/(Bearer )[A-Za-z0-9._-]+/\1[redacted]/g' \
        -e 's/\b(sk|gsk|or)-[A-Za-z0-9._-]+\b/[redacted]/g' \
        -e 's/\b(OPENROUTER_API_KEY|GROQ_API_KEY|CEREBRAS_API_KEY)=([^[:space:]]+)/\1=[redacted]/g'
}

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ -f "$ROOT/.env" ]]; then
    set -a
    # shellcheck disable=SC1091
    source "$ROOT/.env"
    set +a
fi

if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-false}" != "true" && "${CORTEX_ENABLE_OLLAMA:-false}" != "true" ]]; then
    echo "SKIP: real provider smoke disabled"
    exit 0
fi

echo "=== Real Provider Smoke Test ==="

cargo build --release --bin cortex >/dev/null

BIN="$ROOT/target/release/cortex"
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR"
export CORTEX_ALLOW_MOCK_FALLBACK=false

if ! RUN_OUTPUT=$($BIN run --provider-mode real --tool worker.answer_simple --text "tiny smoke" 2>&1); then
    echo "FAIL: cortex run --provider-mode real failed"
    printf '%s\n' "$RUN_OUTPUT" | redact_output
    exit 1
fi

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
if [ "$PROVIDER" = "mock" ]; then
    echo "FAIL: real-provider smoke resolved to mock"
    exit 1
fi

OUTPUT_LEN=$(printf '%s' "$RESULT_TEXT" | wc -c | tr -d ' ')

echo "provider=$PROVIDER"
echo "model=$MODEL"
echo "latency_ms=$LATENCY_MS"
echo "output_len=$OUTPUT_LEN"

echo "=== Real provider smoke test passed ==="
