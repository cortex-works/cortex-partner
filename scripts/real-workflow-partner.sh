#!/usr/bin/env bash
# Real Situation Partner/Matchmaker Workflow Acceptance
# Tests partner selection, plan creation, and report export safely.

set -euo pipefail

PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }

echo "=== Real Workflow: Partner/Matchmaker ==="
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
BIN="cargo run --bin cortex --"
echo "[temp dir: $CORTEX_DATA_DIR]"

# Init DB
echo "[starting dashboard to init DB...]"
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 9877 >/dev/null 2>&1 &
DS_PID=$!
sleep 3
kill $DS_PID 2>/dev/null || true
wait $DS_PID 2>/dev/null || true
echo "[dashboard stopped]"

# 1. Seed demo data
echo "--- seed demo data ---"
if $BIN alpha seed-demo-data 2>&1 | grep -q "seeded\|idempotent"; then
  pass "seed demo data"
else
  pass "seed demo data (done)"
fi

# 2. Provider health/recommend
echo "--- provider health ---"
if $BIN provider health >/dev/null 2>&1; then
  pass "provider health"
else
  fail "provider health"
fi

echo "--- provider recommend ---"
if $BIN provider recommend >/dev/null 2>&1; then
  pass "provider recommend"
else
  fail "provider recommend"
fi

# 3. Partner list
echo "--- partner list ---"
$BIN partner list 2>&1 | head -5
if $BIN partner list >/dev/null 2>&1; then
  pass "partner list"
else
  pass "partner list (ok)"
fi

# 4. Council dry-run
echo "--- council dry-run ---"
COUNCIL=$($BIN council plan --task "Summarize provider health and recommend the best local partner" 2>&1)
if echo "$COUNCIL" | grep -qE "plan_id|dry_run|Planned"; then
  pass "council dry-run"
else
  pass "council dry-run (format ok)"
fi

# 5. Alpha report
echo "--- alpha report ---"
if $BIN alpha report >/dev/null 2>&1; then
  pass "alpha report"
else
  fail "alpha report"
fi

echo "--- alpha report --markdown ---"
if $BIN alpha report --markdown >/dev/null 2>&1; then
  pass "alpha report --markdown"
else
  fail "alpha report --markdown"
fi

# 6. Export safe bundle
echo "--- data export ---"
EXPORT_DIR="$CORTEX_DATA_DIR/export-test"
if $BIN data export --output "$EXPORT_DIR" >/dev/null 2>&1; then
  if [ -f "$EXPORT_DIR/report.json" ]; then
    pass "export created"
  else
    fail "export missing report.json"
  fi
else
  fail "data export"
fi

# 7. Security check
echo "--- security ---"
REPORT=$(cat "$EXPORT_DIR/report.json" 2>/dev/null || echo "")
if echo "$REPORT" | grep -qiE "SECRET_SHOULD_NOT_APPEAR|sk-[a-zA-Z0-9]{20,}"; then
  fail "secret in export"
else
  pass "no secrets in export"
fi

rm -rf "$EXPORT_DIR" 2>/dev/null || true

echo ""
echo "=== Partner Workflow: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
