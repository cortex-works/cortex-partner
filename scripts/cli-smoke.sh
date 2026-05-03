#!/usr/bin/env bash
set -euo pipefail

echo "=== CLI Smoke Test ==="

cargo build --release --bin cortex >/dev/null

BIN="$(pwd)/target/release/cortex"
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR"
export CORTEX_PROVIDER_MODE=mock

echo "--- config validate ---"
CONFIG_OUTPUT=$($BIN config validate)
echo "$CONFIG_OUTPUT"
echo "$CONFIG_OUTPUT" | grep -q "Config valid."
echo "PASS: config validate"

echo "--- provider list ---"
LIST_OUTPUT=$($BIN provider list)
echo "$LIST_OUTPUT"
echo "$LIST_OUTPUT" | grep -q "OpenRouter"
echo "PASS: provider list"

echo "--- provider doctor --soft ---"
DOCTOR_OUTPUT=$($BIN provider doctor --soft 2>&1)
echo "$DOCTOR_OUTPUT"
echo "$DOCTOR_OUTPUT" | grep -q "provider_id:"
echo "PASS: provider doctor --soft"

echo "--- job submit ---"
SUBMIT_OUTPUT=$($BIN job submit --tool worker.answer_simple --text "test smoke")
echo "$SUBMIT_OUTPUT"
echo "$SUBMIT_OUTPUT" | grep -q "^job_id: "
echo "$SUBMIT_OUTPUT" | grep -q "^status: queued$"
JOB_ID=$(echo "$SUBMIT_OUTPUT" | awk '/^job_id: /{print $2}')
if [ -z "${JOB_ID:-}" ]; then
    echo "FAIL: job_id missing from submit output"
    exit 1
fi
echo "JOB_ID=$JOB_ID"
echo "PASS: job submit returns queued"

echo "--- job status ---"
STATUS_OUTPUT=$($BIN job status --job-id "$JOB_ID")
echo "$STATUS_OUTPUT"
echo "$STATUS_OUTPUT" | grep -q "^State: queued$"
echo "PASS: job status queued"

echo "--- worker drain ---"
DRAIN_OUTPUT=$($BIN worker drain --provider-mode mock --batch-size 5 --max-iterations 5)
echo "$DRAIN_OUTPUT"
echo "$DRAIN_OUTPUT" | grep -q "^completed: 1$"
echo "PASS: worker drain"

echo "--- job result ---"
RESULT_OUTPUT=$($BIN job result --job-id "$JOB_ID")
echo "$RESULT_OUTPUT"
RESULT_TEXT=$(echo "$RESULT_OUTPUT" | sed -n 's/^Output: //p' | head -n 1)
if [ -z "${RESULT_TEXT:-}" ]; then
    echo "FAIL: job result output is empty"
    exit 1
fi
echo "PASS: job result"

echo "--- run sync ---"
RUN_OUTPUT=$($BIN run --provider-mode mock --tool worker.answer_simple --text "hello")
echo "$RUN_OUTPUT"
RUN_TEXT=$(echo "$RUN_OUTPUT" | sed -n 's/^Result: //p' | head -n 1)
if [ -z "${RUN_TEXT:-}" ]; then
    echo "FAIL: run sync output is empty"
    exit 1
fi
echo "PASS: run sync"

echo ""
echo "=== All CLI smoke tests passed ==="
