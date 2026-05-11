#!/bin/bash

CORTEX_BIN="${CORTEX_BIN:-target/debug/cortex}"
FAILED=0
PASSED=0

if [[ ! -x "$CORTEX_BIN" ]]; then
    echo "ERROR: cortex binary not found or not executable at $CORTEX_BIN" >&2
    exit 1
fi

log_pass() {
    echo "  ✓ $1"
    ((PASSED++))
}

log_fail() {
    echo "  ✗ $1"
    ((FAILED++))
}

# Create temp isolated data dir for this proof
TEMP_DATA_DIR="$(mktemp -d)"
export CORTEX_DATA_DIR="$TEMP_DATA_DIR"
export CORTEX_COMPACT_SNAPSHOT_RETENTION=2
export CORTEX_PROVIDER_MODE=mock
unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

cleanup() {
    rm -rf "$TEMP_DATA_DIR"
}
trap cleanup EXIT

echo "[compact-snapshot-store-proof] starting with isolated CORTEX_DATA_DIR=$TEMP_DATA_DIR"
echo ""

echo "=== Step 0: Validate tool IDs ==="

# Verify required tool IDs exist in catalog
CATALOG=$("$CORTEX_BIN" tools catalog 2>/dev/null)
REQUIRED_TOOLS=("project.files.read" "project.files.list" "project.git.status" "cortex.provider.health")

for TOOL_ID in "${REQUIRED_TOOLS[@]}"; do
    if echo "$CATALOG" | grep -q "$TOOL_ID"; then
        log_pass "tool $TOOL_ID found in catalog"
    else
        log_fail "tool $TOOL_ID NOT found in catalog"
    fi
done

echo ""
echo "=== Step 1: Initialize database ==="

# Initialize database by running a tool
if "$CORTEX_BIN" tools dynamic-run project.files.read --json-args '{"path":"README.md"}' --compact --json > /dev/null 2>&1; then
    log_pass "database initialized"
else
    log_fail "database initialization failed"
fi

echo ""
echo "=== Step 2: Create snapshot entries ==="

# Run 3 different dynamic tools to create snapshots (with retention=2, this will trigger pruning)
if "$CORTEX_BIN" tools dynamic-run project.files.list --json-args '{"path":"."}' --compact --json > /dev/null 2>&1; then
    log_pass "created snapshot 1 (files.list)"
else
    log_fail "snapshot 1 creation failed"
fi

if "$CORTEX_BIN" tools dynamic-run project.git.status --json-args '{}' --compact --json > /dev/null 2>&1; then
    log_pass "created snapshot 2 (git.status)"
else
    log_fail "snapshot 2 creation failed"
fi

if "$CORTEX_BIN" tools dynamic-run cortex.provider.health --json-args '{}' --compact --json > /dev/null 2>&1; then
    log_pass "created snapshot 3 (cortex.provider.health)"
else
    log_fail "snapshot 3 creation failed"
fi

echo ""
echo "=== Step 3: Query snapshot store status ==="

# Get snapshot status as JSON
STATUS_JSON=$("$CORTEX_BIN" tools snapshot-status --json 2>/dev/null)

if [ -z "$STATUS_JSON" ]; then
    log_fail "snapshot-status returned empty output"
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
TOTAL_SOURCE_BYTES=$(echo "$STATUS_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('total_source_bytes', 0))" 2>/dev/null) || TOTAL_SOURCE_BYTES="0"
TOTAL_RESPONSE_BYTES=$(echo "$STATUS_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('total_response_bytes', 0))" 2>/dev/null) || TOTAL_RESPONSE_BYTES="0"
TOTAL_JSON_BYTES=$(echo "$STATUS_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('total_compact_json_bytes', 0))" 2>/dev/null) || TOTAL_JSON_BYTES="0"

if [ "$TOTAL_SNAPSHOTS" -ge 1 ]; then
    log_pass "total_snapshots >= 1 ($TOTAL_SNAPSHOTS)"
else
    log_fail "total_snapshots < 1 ($TOTAL_SNAPSHOTS)"
fi

if [ "$TOTAL_SNAPSHOTS" -le "$RETAINED_LIMIT" ]; then
    log_pass "total_snapshots <= retained_limit ($TOTAL_SNAPSHOTS <= $RETAINED_LIMIT)"
else
    log_fail "total_snapshots > retained_limit ($TOTAL_SNAPSHOTS > $RETAINED_LIMIT)"
fi

if [ "$RETAINED_LIMIT" -eq 2 ]; then
    log_pass "retained_limit is 2 (CORTEX_COMPACT_SNAPSHOT_RETENTION env works)"
else
    log_fail "retained_limit is not 2 ($RETAINED_LIMIT)"
fi

if [ "$TOTAL_SOURCE_BYTES" -gt 0 ]; then
    log_pass "total_source_bytes > 0 ($TOTAL_SOURCE_BYTES)"
else
    log_fail "total_source_bytes <= 0 ($TOTAL_SOURCE_BYTES)"
fi

if [ "$TOTAL_RESPONSE_BYTES" -gt 0 ]; then
    log_pass "total_response_bytes > 0 ($TOTAL_RESPONSE_BYTES)"
else
    log_fail "total_response_bytes <= 0 ($TOTAL_RESPONSE_BYTES)"
fi

if [ "$TOTAL_JSON_BYTES" -gt 0 ]; then
    log_pass "total_compact_json_bytes > 0 ($TOTAL_JSON_BYTES)"
else
    log_fail "total_compact_json_bytes <= 0 ($TOTAL_JSON_BYTES)"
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
echo "=== Step 4: Test pruning confirmation ==="

# Test that missing confirm is rejected
if ! "$CORTEX_BIN" tools snapshot-prune > /dev/null 2>&1; then
    log_pass "snapshot-prune rejects missing --confirm"
else
    log_fail "snapshot-prune accepted missing --confirm (safety regression)"
fi

# Test that invalid confirm string is rejected
if ! "$CORTEX_BIN" tools snapshot-prune --confirm invalid-string > /dev/null 2>&1; then
    log_pass "snapshot-prune rejects invalid confirmation string"
else
    log_fail "snapshot-prune accepted invalid confirmation string"
fi

# Test valid confirmation
PRUNE_OUTPUT=$("$CORTEX_BIN" tools snapshot-prune --confirm prune-compact-snapshots 2>&1)
if echo "$PRUNE_OUTPUT" | grep -q "Pruned compact snapshots:"; then
    log_pass "snapshot-prune executed successfully with correct confirmation"
else
    log_fail "snapshot-prune output missing expected format"
fi

# Verify prune rejection message format
# allowed-false-pass-exception: this captures the expected rejection text after the command fails.
PRUNE_ERR=$("$CORTEX_BIN" tools snapshot-prune 2>&1 || true)
if echo "$PRUNE_ERR" | grep -q "Snapshot prune requires explicit confirmation"; then
    log_pass "snapshot-prune shows explicit confirmation message"
else
    log_fail "snapshot-prune missing explicit confirmation message"
fi

echo ""
echo "=== Step 5: Verify state after pruning ==="

# Verify snapshot count is within retention limit after pruning
STATUS_JSON_AFTER=$("$CORTEX_BIN" tools snapshot-status --json 2>/dev/null)
TOTAL_SNAPSHOTS_AFTER=$(echo "$STATUS_JSON_AFTER" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('total_snapshots', 0))" 2>/dev/null) || TOTAL_SNAPSHOTS_AFTER="0"
RETAINED_LIMIT_AFTER=$(echo "$STATUS_JSON_AFTER" | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('retained_limit', 0))" 2>/dev/null) || RETAINED_LIMIT_AFTER="0"

if [ "$TOTAL_SNAPSHOTS_AFTER" -le "$RETAINED_LIMIT_AFTER" ]; then
    log_pass "after prune: snapshots within limit ($TOTAL_SNAPSHOTS_AFTER <= $RETAINED_LIMIT_AFTER)"
else
    log_fail "after prune: snapshots exceed limit ($TOTAL_SNAPSHOTS_AFTER > $RETAINED_LIMIT_AFTER)"
fi

echo ""
echo "=== Step 6: Verify text output format ==="

# Get text format output
TEXT_OUTPUT=$("$CORTEX_BIN" tools snapshot-status 2>&1)
if echo "$TEXT_OUTPUT" | grep -q "Compact snapshots:"; then
    log_pass "text output includes 'Compact snapshots' label"
else
    log_fail "text output missing 'Compact snapshots' label"
fi

if echo "$TEXT_OUTPUT" | grep -q "Retention limit:"; then
    log_pass "text output includes 'Retention limit' label"
else
    log_fail "text output missing 'Retention limit' label"
fi

if echo "$TEXT_OUTPUT" | grep -q "Total source bytes:"; then
    log_pass "text output includes 'Total source bytes' label"
else
    log_fail "text output missing 'Total source bytes' label"
fi

if echo "$TEXT_OUTPUT" | grep -q "Total response bytes:"; then
    log_pass "text output includes 'Total response bytes' label"
else
    log_fail "text output missing 'Total response bytes' label"
fi

if echo "$TEXT_OUTPUT" | grep -q "Total compact JSON bytes:"; then
    log_pass "text output includes 'Total compact JSON bytes' label"
else
    log_fail "text output missing 'Total compact JSON bytes' label"
fi

echo ""
echo "=== Step 7: snapshot-list and snapshot-read ==="

# snapshot-list --json should parse as array
LIST_JSON=$("$CORTEX_BIN" tools snapshot-list --json 2>&1)
if echo "$LIST_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); assert isinstance(d, list)" 2>/dev/null; then
    log_pass "snapshot-list --json parses as array"
else
    log_fail "snapshot-list --json did not parse as array"
fi

# snapshot-list text output should include read tip
LIST_TEXT=$("$CORTEX_BIN" tools snapshot-list 2>&1)
if echo "$LIST_TEXT" | grep -q "Tip: read with cortex tools snapshot-read --id <snapshot-id> --json"; then
    log_pass "snapshot-list text includes snapshot-read tip"
else
    log_fail "snapshot-list text missing snapshot-read tip"
fi

# snapshot-list should have at least one snapshot (we created them above via dynamic tool)
SNAPSHOT_COUNT=$(echo "$LIST_JSON" | python3 -c "import sys, json; print(len(json.load(sys.stdin)))" 2>/dev/null)
if [ "${SNAPSHOT_COUNT:-0}" -ge 1 ]; then
    log_pass "snapshot-list has at least 1 snapshot after proof creates them (count=$SNAPSHOT_COUNT)"
else
    log_fail "snapshot-list has no snapshots (expected >=1)"
fi

# snapshot-list --limit 1 should return <=1
LIST_LIMIT_JSON=$("$CORTEX_BIN" tools snapshot-list --limit 1 --json 2>&1)
LIMIT_COUNT=$(echo "$LIST_LIMIT_JSON" | python3 -c "import sys, json; print(len(json.load(sys.stdin)))" 2>/dev/null)
if [ "${LIMIT_COUNT:-99}" -le 1 ]; then
    log_pass "snapshot-list --limit 1 returns <=1 result"
else
    log_fail "snapshot-list --limit 1 returned more than 1 result"
fi

# snapshot-list items have expected fields
if PROOF_LIST="$LIST_JSON" python3 -c "
import sys, json, os
items = json.loads(os.environ['PROOF_LIST'])
assert len(items) >= 1, 'list is empty'
item = items[0]
for field in ('id', 'tool_id', 'created_at', 'read_mode', 'read_stability_note', 'resource_mode', 'compact_json_bytes', 'snapshot_uri', 'live_uri'):
    assert field in item, f'missing field: {field}'
assert item['read_mode'] == 'snapshot'
assert item['compact_json_bytes'] > 0
assert item['snapshot_uri'].startswith('cortex://compact/')
" 2>/dev/null; then
    log_pass "snapshot-list items contain required persisted snapshot fields"
else
    log_fail "snapshot-list items missing required persisted snapshot fields"
fi

# snapshot-read by first id
FIRST_ID=$(echo "$LIST_JSON" | python3 -c "import sys, json; items=json.load(sys.stdin); print(items[0]['id'] if items else '')" 2>/dev/null)
if [ -n "$FIRST_ID" ]; then
    READ_JSON=$("$CORTEX_BIN" tools snapshot-read --id "$FIRST_ID" --json 2>&1)
    if echo "$READ_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); assert d.get('id')" 2>/dev/null; then
        log_pass "snapshot-read --id <first-id> --json parses"
    else
        log_fail "snapshot-read --id <first-id> --json did not parse"
    fi

    # read_mode must be snapshot (strict)
    READ_MODE=$(echo "$READ_JSON" | python3 -c "import sys, json; print(json.load(sys.stdin).get('read_mode', ''))" 2>/dev/null)
    if [ "$READ_MODE" = "snapshot" ]; then
        log_pass "snapshot-read result read_mode=snapshot (strict)"
    else
        log_fail "snapshot-read result read_mode='$READ_MODE' (expected snapshot, got different mode)"
    fi

    # read_stability_note must be present
    READ_NOTE=$(echo "$READ_JSON" | python3 -c "import sys, json; print(json.load(sys.stdin).get('read_stability_note', ''))" 2>/dev/null)
    if [ -n "$READ_NOTE" ]; then
        log_pass "snapshot-read result includes read_stability_note"
    else
        log_fail "snapshot-read result missing read_stability_note"
    fi
    
    # resource_mode may vary, but record it
    RESOURCE_MODE=$(echo "$READ_JSON" | python3 -c "import sys, json; print(json.load(sys.stdin).get('resource_mode', ''))" 2>/dev/null)
    
    # compact_json_bytes must be > 0 (proves it was persisted)
    COMPACT_BYTES=$(echo "$READ_JSON" | python3 -c "import sys, json; print(json.load(sys.stdin).get('compact_json_bytes', 0))" 2>/dev/null)
    if [ "${COMPACT_BYTES:-0}" -gt 0 ]; then
        log_pass "snapshot-read compact_json_bytes=$COMPACT_BYTES > 0"
    else
        log_fail "snapshot-read compact_json_bytes must be > 0, got $COMPACT_BYTES"
    fi

    # compact_result should be present and non-null
    if echo "$READ_JSON" | python3 -c "import sys, json; d=json.load(sys.stdin); assert d.get('compact_result') is not None" 2>/dev/null; then
        log_pass "snapshot-read result contains compact_result"
    else
        log_fail "snapshot-read result missing compact_result"
    fi

    READ_TEXT=$("$CORTEX_BIN" tools snapshot-read --id "$FIRST_ID" 2>&1)
    if echo "$READ_TEXT" | grep -q "read_stability_note:"; then
        log_pass "snapshot-read text includes read_stability_note"
    else
        log_fail "snapshot-read text missing read_stability_note"
    fi

    if echo "$READ_TEXT" | grep -q "live_uri:"; then
        log_pass "snapshot-read text includes live_uri"
    else
        log_fail "snapshot-read text missing live_uri"
    fi
else
    log_fail "could not get first snapshot id for snapshot-read test"
fi

# snapshot-read unknown id should fail with exit code 1
if ! "$CORTEX_BIN" tools snapshot-read --id "nonexistent-id-zzzz" > /dev/null 2>&1; then
    log_pass "snapshot-read unknown id exits non-zero"
else
    log_fail "snapshot-read unknown id did not fail"
fi

echo ""
echo "=== Step 8: Secret scan proof output ==="

# Ensure no secrets in text or JSON output
if echo "$TEXT_OUTPUT" | grep -iE "SECRET|API_KEY|sk-|AIza|private.*key" > /dev/null 2>&1; then
    log_fail "found potential secrets in text output"
else
    log_pass "no secrets found in text output"
fi

if echo "$STATUS_JSON_AFTER" | grep -iE "SECRET|API_KEY|sk-|AIza|private.*key" > /dev/null 2>&1; then
    log_fail "found potential secrets in JSON output"
else
    log_pass "no secrets found in JSON output"
fi

if echo "$LIST_JSON" | grep -iE "SECRET|API_KEY|sk-|AIza|private.*key" > /dev/null 2>&1; then
    log_fail "found potential secrets in snapshot-list output"
else
    log_pass "no secrets in snapshot-list output"
fi

echo ""
echo "=== Compact Snapshot Store Proof Summary ==="
echo "passed: $PASSED"
echo "failed: $FAILED"

if [ "$FAILED" -eq 0 ]; then
    echo "status: PASS"
    exit 0
else
    echo "status: FAIL"
    exit 1
fi
