#!/usr/bin/env bash
set -euo pipefail

echo "=== CLI Smoke Test ==="

# Build
echo "--- build ---"
cargo build --release --bin cortex 2>&1 | tail -1

BIN="$(pwd)/target/release/cortex"

# Config validate
echo "--- config validate ---"
$BIN config validate
echo "PASS: config validate"

# Provider list
echo "--- provider list ---"
$BIN provider list
echo "PASS: provider list"

# Provider doctor (may exit non-zero due to missing API keys)
echo "--- provider doctor ---"
set +e
$BIN provider doctor
echo "exit code: $?"
set -e

# Job submit (should return queued)
echo "--- job submit ---"
RESULT=$($BIN job submit --tool worker.answer_simple --text "test smoke")
echo "$RESULT"
echo "$RESULT" | grep -q "job_id"
echo "$RESULT" | grep -q "queued"
JOB_ID=$(echo "$RESULT" | grep "job_id" | awk '{print $2}')
echo "JOB_ID=$JOB_ID"
echo "PASS: job submit returns queued"

# Job status
echo "--- job status ---"
$BIN job status --job-id "$JOB_ID"
echo "PASS: job status"

# Empty input should fail
echo "--- empty input ---"
set +e
$BIN job submit --tool test --text "" 2>/dev/null
EC=$?
set -e
if [ "$EC" -ne 0 ]; then
    echo "PASS: empty input rejected (exit $EC)"
else
    echo "FAIL: empty input should be rejected"
    exit 1
fi

# Missing file should fail
echo "--- missing file ---"
set +e
$BIN job submit --tool test --input-file /nonexistent 2>/dev/null
EC=$?
set -e
if [ "$EC" -ne 0 ]; then
    echo "PASS: missing file rejected (exit $EC)"
else
    echo "FAIL: missing file should be rejected"
    exit 1
fi

# Run (synchronous)
echo "--- run sync ---"
$BIN run --tool worker.answer_simple --text "hello"
echo "PASS: run sync"

echo ""
echo "=== All CLI smoke tests passed ==="
