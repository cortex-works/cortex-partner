#!/bin/bash

CORTEX_BIN="${CORTEX_BIN:-target/debug/cortex}"
FAILED=0
PASSED=0

log_pass() {
    echo "  ✓ $1"
    ((PASSED++))
}

log_fail() {
    echo "  ✗ $1"
    ((FAILED++))
}

echo "[compact-snapshot-store-proof] starting"

echo ""
echo "=== Step 1: Query snapshot store status ==="

# Get snapshot status as JSON
STATUS_JSON=$("$CORTEX_BIN" tools snapshot-status --json 2>/dev/null)

if [ -z "$STATUS_JSON" ]; then
    log_fail "snapshot-status returned empty output"
    exit 1
else
    log_pass "snapshot-status returned output"
fi

# Validate JSON structure
if echo "$STATUS_JSON" | python3 -m json.tool > /dev/null 2>&1; then
    log_pass "snapshot-status output is valid JSON"
else
    log_fail "snapshot-status output is not valid JSON"
fi

# Extract and validate fields
TOTAL_SNAPSHOTS=$(echo "$STATUS_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('total_snapshots', 0))" 2>/dev/null) || TOTAL_SNAPSHOTS="0"
RETAINED_LIMIT=$(echo "$STATUS_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('retained_limit', 0))" 2>/dev/null) || RETAINED_LIMIT="0"
TOTAL_BYTES=$(echo "$STATUS_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('total_compact_bytes', 0))" 2>/dev/null) || TOTAL_BYTES="0"

if [ "$RETAINED_LIMIT" -gt 0 ]; then
    log_pass "retained_limit > 0 ($RETAINED_LIMIT)"
else
    log_fail "retained_limit <= 0 ($RETAINED_LIMIT)"
fi

if [ "$TOTAL_SNAPSHOTS" -ge 0 ]; then
    log_pass "total_snapshots >= 0 ($TOTAL_SNAPSHOTS)"
else
    log_fail "total_snapshots < 0 ($TOTAL_SNAPSHOTS)"
fi

if [ "$TOTAL_BYTES" -ge 0 ]; then
    log_pass "total_compact_bytes >= 0 ($TOTAL_BYTES)"
else
    log_fail "total_compact_bytes < 0 ($TOTAL_BYTES)"
fi

# Test that oldest/newest are present if snapshots exist
if [ "$TOTAL_SNAPSHOTS" -gt 0 ]; then
    OLDEST=$(echo "$STATUS_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('oldest_created_at', ''))" 2>/dev/null) || OLDEST=""
    NEWEST=$(echo "$STATUS_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('newest_created_at', ''))" 2>/dev/null) || NEWEST=""
    
    if [ -n "$OLDEST" ]; then
        log_pass "oldest_created_at is present when snapshots exist"
    else
        log_fail "oldest_created_at is missing"
    fi
    
    if [ -n "$NEWEST" ]; then
        log_pass "newest_created_at is present when snapshots exist"
    else
        log_fail "newest_created_at is missing"
    fi
fi

echo ""
echo "=== Step 2: Test pruning command ==="

# Test that invalid confirm string is rejected
if ! "$CORTEX_BIN" tools snapshot-prune --confirm invalid-string > /dev/null 2>&1; then
    log_pass "snapshot-prune rejects invalid confirmation string"
else
    log_fail "snapshot-prune accepted invalid confirmation string"
fi

# Test valid confirmation (may prune 0 if under limit)
PRUNE_OUTPUT=$("$CORTEX_BIN" tools snapshot-prune --confirm prune-compact-snapshots 2>&1)
if echo "$PRUNE_OUTPUT" | grep -q "Pruned"; then
    log_pass "snapshot-prune executed successfully"
else
    log_fail "snapshot-prune output missing expected format"
fi

# Verify snapshot count is still valid after pruning
STATUS_JSON_AFTER=$("$CORTEX_BIN" tools snapshot-status --json 2>/dev/null)
TOTAL_SNAPSHOTS_AFTER=$(echo "$STATUS_JSON_AFTER" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('total_snapshots', 0))" 2>/dev/null) || TOTAL_SNAPSHOTS_AFTER="0"
RETAINED_LIMIT_AFTER=$(echo "$STATUS_JSON_AFTER" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('retained_limit', 0))" 2>/dev/null) || RETAINED_LIMIT_AFTER="0"

if [ "$TOTAL_SNAPSHOTS_AFTER" -le "$RETAINED_LIMIT_AFTER" ]; then
    log_pass "post-prune snapshots <= retention limit ($TOTAL_SNAPSHOTS_AFTER <= $RETAINED_LIMIT_AFTER)"
else
    log_fail "post-prune snapshots > retention limit ($TOTAL_SNAPSHOTS_AFTER > $RETAINED_LIMIT_AFTER)"
fi

echo ""
echo "=== Step 3: Test text output format ==="

# Test text output (no --json flag)
STATUS_TEXT=$("$CORTEX_BIN" tools snapshot-status 2>&1)

if echo "$STATUS_TEXT" | grep -q "Total snapshots"; then
    log_pass "snapshot-status text output includes field labels"
else
    log_fail "snapshot-status text output missing field labels"
fi

if echo "$STATUS_TEXT" | grep -q "Retention limit"; then
    log_pass "snapshot-status text output shows retention limit"
else
    log_fail "snapshot-status text output missing retention limit"
fi

echo ""
echo "=== Compact Snapshot Store Proof Summary ==="
echo "  passed: $PASSED"
echo "  failed: $FAILED"

if [ $FAILED -eq 0 ]; then
    echo "  status: PASS"
    exit 0
else
    echo "  status: FAIL"
    exit 1
fi
