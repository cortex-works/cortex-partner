#!/usr/bin/env bash
# Partner Workflow Smoke Test
# Safe. No provider calls. No secrets.
set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
echo "=== Partner Workflow Smoke ==="
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
BIN="cargo run --bin cortex --"

cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 9881 >/dev/null 2>&1 &
P=$!; sleep 2; kill $P 2>/dev/null; wait $P 2>/dev/null; true

for uc in repo_summary provider_report diff_triage issue_report local_data acceptance_summary coding_help_readonly provider_selection; do
  echo "--- $uc ---"
  if $BIN partner workflow --use-case "$uc" --mock-tools >/dev/null 2>&1; then pass "$uc"; else fail "$uc"; fi
done

echo "--- all use cases ---"
if $BIN partner workflow --all --mock-tools >/dev/null 2>&1; then pass "all"; else fail "all"; fi

echo "--- partner-workflow benchmark ---"
if $BIN partner benchmark-tokens --scenario repo_summary_large --use-tools --large --partner-workflow >/dev/null 2>&1; then pass "benchmark --partner-workflow"; else fail "benchmark --partner-workflow"; fi

echo "--- quality matrix ---"
if $BIN partner quality-matrix --json 2>&1 | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then pass "quality-matrix json"; else fail "quality-matrix json"; fi

echo "--- provider parity ---"
if $BIN partner provider-parity --json 2>&1 | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then pass "provider-parity json"; else fail "provider-parity json"; fi

echo "--- recommend-provider ---"
if $BIN partner recommend-provider --use-case repo_summary --json >/dev/null 2>&1; then pass "recommend-provider"; else fail "recommend-provider"; fi

echo "--- security ---"
ALL=$($BIN partner quality-matrix --json 2>&1)
if echo "$ALL" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then fail "secret in output"; else pass "no secrets"; fi

echo ""
echo "=== Partner Workflow Smoke: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
