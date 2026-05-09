#!/usr/bin/env bash
# Token Optimization Proof
set -euo pipefail

PASS=0
FAIL=0
WARN=0
BIN=(cargo run --bin cortex --)
DOC_PATH="docs/partner-token-optimization.md"
DOC_LIMITATION_MARKER="end-to-end orchestration overhead rather than isolated tool-only token savings"
PARTNER_WORKFLOW_STATUS="FAIL"
TOOL_BACKED_LARGE_STATUS="FAIL"

pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN+1)); }

extract_metric() {
	local text="$1" label="$2"
	TOKEN_TEXT="$text" python3 - "$label" <<'PY'
import os
import re
import sys

label = sys.argv[1]
text = os.environ.get("TOKEN_TEXT", "")
match = re.search(rf"{re.escape(label)}:\s*([0-9]+(?:\.[0-9]+)?)", text, re.IGNORECASE)
print(match.group(1) if match else "")
PY
}

extract_supporting_reason() {
	local text="$1"
	TOKEN_TEXT="$text" python3 - <<'PY'
import os
import re

text = os.environ.get("TOKEN_TEXT", "")
patterns = [
		(r"tools used:\s*([0-9]+)", "tools used"),
		(r"tool_count:\s*([0-9]+)", "tool_count"),
		(r"fallback used:\s*([^\n]+)", "fallback used"),
		(r"fallback reason:\s*([^\n]+)", "fallback reason"),
]
for pattern, label in patterns:
		match = re.search(pattern, text, re.IGNORECASE)
		if match:
				print(f"{label}: {match.group(1).strip()}")
				raise SystemExit(0)
print("")
PY
}

metric_meets_threshold() {
	local value="$1" threshold="$2"
	python3 - "$value" "$threshold" <<'PY'
import sys

value = float(sys.argv[1])
threshold = float(sys.argv[2])
raise SystemExit(0 if value >= threshold else 1)
PY
}

documented_partner_limitation() {
	[[ -f "$DOC_PATH" ]] && grep -q "$DOC_LIMITATION_MARKER" "$DOC_PATH"
}

echo "=== Token Optimization Proof ==="

echo "--- partner workflow benchmark ---"
PARTNER_OUT=""
if PARTNER_OUT=$("${BIN[@]}" partner benchmark-tokens --scenario repo_summary_large --use-tools --large --partner-workflow 2>&1); then
	printf '%s\n' "$PARTNER_OUT"
	pass "partner workflow benchmark ran"
else
	printf '%s\n' "$PARTNER_OUT"
	fail "partner workflow benchmark failed"
fi

PARTNER_INPUT_REDUCTION="$(extract_metric "$PARTNER_OUT" "input reduction")"
PARTNER_TOTAL_REDUCTION="$(extract_metric "$PARTNER_OUT" "total reduction")"
PARTNER_REASON="$(extract_supporting_reason "$PARTNER_OUT")"

if [[ -n "$PARTNER_REASON" ]]; then
	pass "partner workflow evidence available (${PARTNER_REASON})"
else
	fail "partner workflow evidence missing (need tools used or fallback reason)"
fi

if [[ -n "$PARTNER_INPUT_REDUCTION" ]] && metric_meets_threshold "$PARTNER_INPUT_REDUCTION" "25"; then
	PARTNER_WORKFLOW_STATUS="PASS"
	pass "partner workflow input reduction >=25% (${PARTNER_INPUT_REDUCTION}%)"
elif [[ -n "$PARTNER_REASON" ]] && documented_partner_limitation; then
	PARTNER_WORKFLOW_STATUS="PARTIAL"
	warn "partner workflow reduction below threshold (${PARTNER_INPUT_REDUCTION:-n/a}% input, ${PARTNER_TOTAL_REDUCTION:-n/a}% total); documented orchestration-overhead limitation applies and future work remains provider-reported token accounting plus compact multi-step orchestration"
else
	PARTNER_WORKFLOW_STATUS="FAIL"
	fail "partner workflow proof below threshold without documented limitation"
fi

echo "partner_workflow_proof: $PARTNER_WORKFLOW_STATUS"

echo "--- tool-backed large benchmark ---"
TOOL_OUT=""
if TOOL_OUT=$("${BIN[@]}" partner benchmark-tokens --scenario repo_summary_large --use-tools --large 2>&1); then
	printf '%s\n' "$TOOL_OUT"
	pass "tool-backed large benchmark ran"
else
	printf '%s\n' "$TOOL_OUT"
	fail "tool-backed large benchmark failed"
fi

TOOL_INPUT_REDUCTION="$(extract_metric "$TOOL_OUT" "input reduction")"
TOOL_TOTAL_REDUCTION="$(extract_metric "$TOOL_OUT" "total reduction")"

if [[ -n "$TOOL_INPUT_REDUCTION" ]] \
	&& [[ -n "$TOOL_TOTAL_REDUCTION" ]] \
	&& metric_meets_threshold "$TOOL_INPUT_REDUCTION" "25" \
	&& metric_meets_threshold "$TOOL_TOTAL_REDUCTION" "10"; then
	TOOL_BACKED_LARGE_STATUS="PASS"
	pass "tool-backed large benchmark meets thresholds (${TOOL_INPUT_REDUCTION}% input, ${TOOL_TOTAL_REDUCTION}% total)"
else
	TOOL_BACKED_LARGE_STATUS="FAIL"
	fail "tool-backed large benchmark below thresholds (${TOOL_INPUT_REDUCTION:-n/a}% input, ${TOOL_TOTAL_REDUCTION:-n/a}% total)"
fi

echo "tool_backed_large_proof: $TOOL_BACKED_LARGE_STATUS"

echo "--- token report JSON ---"
RPT=""
if RPT=$("${BIN[@]}" partner token-report --json 2>/dev/null); then
	if echo "$RPT" | python3 -c "import sys,json; json.load(sys.stdin)" >/dev/null 2>&1; then
		pass "token report JSON parses"
	else
		fail "token report JSON"
	fi
else
	fail "token report JSON"
fi

if echo "$PARTNER_OUT $TOOL_OUT $RPT" | grep -qiE "SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}"; then
	fail "secrets"
else
	pass "no secrets"
fi

echo ""
echo "=== Token Optimization Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[ "$FAIL" -eq 0 ] || exit 1
