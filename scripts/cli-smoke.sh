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
# Provider doctor (may exit non-zero due to missing API keys) - test both modes
echo "--- provider doctor (default) ---"
set +e
$BIN provider doctor
DOCTOR_EC=$?
set -e
echo "doctor exit code: $DOCTOR_EC"
if [ "$DOCTOR_EC" -ne 0 ]; then
    echo "PASS: doctor exits non-zero when unhealthy"
else
    echo "NOTE: doctor exit 0 (all providers healthy or local-only)"
fi

echo "--- provider doctor --soft ---"
$BIN provider doctor --soft
echo "PASS: doctor --soft always exits 0"

echo "--- provider list ---"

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
