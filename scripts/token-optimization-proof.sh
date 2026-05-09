#!/usr/bin/env bash
# Token Optimization Proof
set -euo pipefail

PASS=0
FAIL=0
WARN=0
BIN=(cargo run --quiet --bin cortex --)
PARTNER_WORKFLOW_STATUS="FAIL"
TOOL_BACKED_LARGE_STATUS="FAIL"

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

json_field() {
  local text="$1" field="$2"
  TOKEN_JSON="$text" python3 - "$field" <<'PY'
import json
import os
import sys

field = sys.argv[1]
payload = json.loads(os.environ.get("TOKEN_JSON", "{}"))
value = payload.get(field, "")
print(value if not isinstance(value, bool) else str(value).lower())
PY
}

json_number_ge() {
  local text="$1" field="$2" threshold="$3"
  TOKEN_JSON="$text" python3 - "$field" "$threshold" <<'PY'
import json
import os
import sys

field = sys.argv[1]
threshold = float(sys.argv[2])
payload = json.loads(os.environ.get("TOKEN_JSON", "{}"))
value = float(payload.get(field, 0))
raise SystemExit(0 if value >= threshold else 1)
PY
}

valid_json() {
  python3 -c "import sys,json; json.load(sys.stdin)" >/dev/null 2>&1
}

echo "=== Token Optimization Proof ==="

echo "--- compact partner workflow benchmark ---"
PARTNER_OUT=""
if PARTNER_OUT=$("${BIN[@]}" partner benchmark-tokens --scenario repo_summary_large --use-tools --large --partner-workflow --json 2>&1); then
  printf '%s\n' "$PARTNER_OUT"
  if printf '%s\n' "$PARTNER_OUT" | valid_json; then
    pass "compact partner workflow benchmark JSON parses"
  else
    fail "compact partner workflow benchmark JSON parses"
  fi
else
  printf '%s\n' "$PARTNER_OUT"
  fail "compact partner workflow benchmark failed"
fi

PARTNER_WORKFLOW_STATUS="$(json_field "$PARTNER_OUT" compact_partner_workflow_proof 2>/dev/null || echo FAIL)"
PARTNER_INPUT_REDUCTION="$(json_field "$PARTNER_OUT" input_reduction_percent 2>/dev/null || echo 0)"
PARTNER_TOTAL_REDUCTION="$(json_field "$PARTNER_OUT" total_reduction_percent 2>/dev/null || echo 0)"
PARTNER_COMPACT_RESULTS="$(json_field "$PARTNER_OUT" compact_tool_results_used 2>/dev/null || echo 0)"

if json_number_ge "$PARTNER_OUT" compact_tool_results_used 1; then
  pass "compact partner workflow used tool results (${PARTNER_COMPACT_RESULTS})"
else
  fail "compact partner workflow did not use compact tool results"
fi

if json_number_ge "$PARTNER_OUT" input_reduction_percent 25; then
  pass "compact partner workflow input reduction >=25% (${PARTNER_INPUT_REDUCTION}%)"
else
  fail "compact partner workflow input reduction below 25% (${PARTNER_INPUT_REDUCTION}%)"
fi

case "$PARTNER_WORKFLOW_STATUS" in
  PASS)
    pass "compact partner workflow proof PASS (${PARTNER_INPUT_REDUCTION}% input, ${PARTNER_TOTAL_REDUCTION}% total)"
    ;;
  PARTIAL)
    warn "compact partner workflow proof PARTIAL (${PARTNER_INPUT_REDUCTION}% input, ${PARTNER_TOTAL_REDUCTION}% total)"
    ;;
  *)
    fail "compact partner workflow proof failed (${PARTNER_WORKFLOW_STATUS})"
    ;;
esac

echo "compact_partner_workflow_proof: $PARTNER_WORKFLOW_STATUS"

echo "--- tool-backed large benchmark ---"
TOOL_OUT=""
if TOOL_OUT=$("${BIN[@]}" partner benchmark-tokens --scenario repo_summary_large --use-tools --large --json 2>&1); then
  printf '%s\n' "$TOOL_OUT"
  if printf '%s\n' "$TOOL_OUT" | valid_json; then
    pass "tool-backed large benchmark JSON parses"
  else
    fail "tool-backed large benchmark JSON parses"
  fi
else
  printf '%s\n' "$TOOL_OUT"
  fail "tool-backed large benchmark failed"
fi

TOOL_BACKED_LARGE_STATUS="$(json_field "$TOOL_OUT" tool_backed_large_proof 2>/dev/null || echo FAIL)"
TOOL_INPUT_REDUCTION="$(json_field "$TOOL_OUT" input_reduction_percent 2>/dev/null || echo 0)"
TOOL_TOTAL_REDUCTION="$(json_field "$TOOL_OUT" total_reduction_percent 2>/dev/null || echo 0)"

if json_number_ge "$TOOL_OUT" input_reduction_percent 25 && json_number_ge "$TOOL_OUT" total_reduction_percent 10; then
  pass "tool-backed large benchmark meets thresholds (${TOOL_INPUT_REDUCTION}% input, ${TOOL_TOTAL_REDUCTION}% total)"
else
  fail "tool-backed large benchmark below thresholds (${TOOL_INPUT_REDUCTION}% input, ${TOOL_TOTAL_REDUCTION}% total)"
fi

if [[ "$TOOL_BACKED_LARGE_STATUS" == "PASS" ]]; then
  pass "tool-backed large proof PASS"
else
  fail "tool-backed large proof failed (${TOOL_BACKED_LARGE_STATUS})"
fi

echo "tool_backed_large_proof: $TOOL_BACKED_LARGE_STATUS"

echo "--- token report JSON ---"
RPT=""
if RPT=$("${BIN[@]}" partner token-report --json 2>/dev/null); then
  if printf '%s\n' "$RPT" | valid_json; then
    pass "token report JSON parses"
  else
    fail "token report JSON parses"
  fi
else
  fail "token report JSON command"
fi

SECRET_RE="SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}"
if printf '%s\n%s\n%s\n' "$PARTNER_OUT" "$TOOL_OUT" "$RPT" | grep -qiE "$SECRET_RE"; then
  fail "no secrets"
else
  pass "no secrets"
fi

echo ""
echo "=== Token Optimization Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[ "$FAIL" -eq 0 ] || exit 1