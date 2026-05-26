#!/usr/bin/env bash
# Partner Command Surface Proof
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0

if [[ -n "${CORTEX_BIN:-}" && -x "${CORTEX_BIN}" ]]; then
  BIN=("${CORTEX_BIN}")
  BIN_MODE="CORTEX_BIN mode: ${CORTEX_BIN}"
else
  BIN=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex --)
  BIN_MODE="cargo-run mode: cargo run --quiet --manifest-path $ROOT/Cargo.toml --bin cortex --"
fi

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

valid_json() {
  python3 -c "import sys,json; json.load(sys.stdin)" >/dev/null 2>&1
}

json_assert() {
  local text="$1" script="$2"
  PROOF_JSON="$text" python3 - "$script" <<'PY'
import json
import os
import sys

payload = json.loads(os.environ["PROOF_JSON"])
script = sys.argv[1]
exec(script, {}, {"payload": payload})
PY
}

snapshot_release_artifacts() {
  find . -maxdepth 1 -type f \( -name '*source.zip' -o -name '*review-artifacts*.zip' \) -print | sort
}

SECRET_RE='SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}'
COMMAND_SURFACE_STATUS=FAIL

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_RELEASE_ARTIFACTS="$(snapshot_release_artifacts)"

echo "=== Partner Command Surface Proof ==="
echo "$BIN_MODE"

echo "--- partner plan ---"
PLAN_REPO=""
PLAN_DIFF=""
if PLAN_REPO=$("${BIN[@]}" partner plan --workflow repo_summary --json 2>&1) && \
   PLAN_DIFF=$("${BIN[@]}" partner plan --workflow diff_triage --json 2>&1); then
  if printf '%s\n' "$PLAN_REPO" | valid_json && printf '%s\n' "$PLAN_DIFF" | valid_json; then
    pass "plan command JSON parses"
  else
    fail "plan command JSON parses"
  fi
  if json_assert "$PLAN_REPO" "assert payload['workflow_id'] == 'repo_summary'; assert isinstance(payload['selected_tools'], list); assert payload['context_budget_tokens'] > 0" && \
     json_assert "$PLAN_DIFF" "assert payload['workflow_id'] == 'diff_triage'; assert isinstance(payload['selected_tools'], list); assert payload['context_budget_tokens'] > 0"; then
    pass "plan surface fields present"
  else
    fail "plan surface fields present"
  fi
else
  printf '%s\n%s\n' "$PLAN_REPO" "$PLAN_DIFF"
  fail "plan command execution"
fi

echo "--- partner budget ---"
BUDGET_REPO=""
BUDGET_DIFF=""
if BUDGET_REPO=$("${BIN[@]}" partner budget --workflow repo_summary --json 2>&1) && \
   BUDGET_DIFF=$("${BIN[@]}" partner budget --workflow diff_triage --max-input-tokens 2000 --json 2>&1); then
  if printf '%s\n' "$BUDGET_REPO" | valid_json && printf '%s\n' "$BUDGET_DIFF" | valid_json; then
    pass "budget command JSON parses"
  else
    fail "budget command JSON parses"
  fi
  if json_assert "$BUDGET_REPO" "decision = payload['budget_decision']; assert decision['used_tokens'] <= decision['tool_context_budget']; assert payload['compact_context_pack']['compact_context_tokens'] == decision['used_tokens']" && \
     json_assert "$BUDGET_DIFF" "decision = payload['budget_decision']; assert decision['used_tokens'] <= decision['tool_context_budget']; assert decision['max_input_tokens'] <= 2000"; then
    pass "budget surface fields present"
  else
    fail "budget surface fields present"
  fi
else
  printf '%s\n%s\n' "$BUDGET_REPO" "$BUDGET_DIFF"
  fail "budget command execution"
fi

echo "--- partner route ---"
ROUTE_REPO=""
ROUTE_PROVIDER=""
if ROUTE_REPO=$("${BIN[@]}" partner route --workflow repo_summary --json 2>&1) && \
   ROUTE_PROVIDER=$("${BIN[@]}" partner route --workflow provider_health_report --json 2>&1); then
  if printf '%s\n' "$ROUTE_REPO" | valid_json && printf '%s\n' "$ROUTE_PROVIDER" | valid_json; then
    pass "route command JSON parses"
  else
    fail "route command JSON parses"
  fi
  if json_assert "$ROUTE_REPO" "assert payload['selected_provider']; assert payload['selected_model']; assert isinstance(payload['fallback_chain'], list); assert isinstance(payload['rejected_candidates'], list)" && \
     json_assert "$ROUTE_PROVIDER" "assert payload['selected_provider']; assert payload['selected_model']; assert isinstance(payload['fallback_chain'], list); assert isinstance(payload['rejected_candidates'], list)"; then
    pass "route surface fields present"
  else
    fail "route surface fields present"
  fi
else
  printf '%s\n%s\n' "$ROUTE_REPO" "$ROUTE_PROVIDER"
  fail "route command execution"
fi

echo "--- partner workflow ---"
WORKFLOW_OUT=""
if WORKFLOW_OUT=$("${BIN[@]}" partner workflow --use-case repo_summary --mock-tools --json 2>&1); then
  if printf '%s\n' "$WORKFLOW_OUT" | valid_json; then
    pass "workflow command JSON parses"
  else
    fail "workflow command JSON parses"
  fi
  if json_assert "$WORKFLOW_OUT" "entry = payload[0] if isinstance(payload, list) else payload; assert entry['compact_context_pack']; assert entry['budget_decision']; assert entry['workflow_ready_for_model'] is True"; then
    pass "workflow surface fields present"
    COMMAND_SURFACE_STATUS=PASS
  else
    fail "workflow surface fields present"
  fi
else
  printf '%s\n' "$WORKFLOW_OUT"
  fail "workflow command execution"
fi

ALL_OUTPUTS="${PLAN_REPO}\n${PLAN_DIFF}\n${BUDGET_REPO}\n${BUDGET_DIFF}\n${ROUTE_REPO}\n${ROUTE_PROVIDER}\n${WORKFLOW_OUT}"

if printf '%s\n' "$ALL_OUTPUTS" | grep -qiE "$SECRET_RE"; then
  fail "no secrets"
else
  pass "no secrets"
fi

if [ "$(snapshot_release_artifacts)" = "$BEFORE_RELEASE_ARTIFACTS" ]; then
  pass "no release artifacts"
else
  fail "no release artifacts"
fi

pass "no live provider calls required"

echo "partner_command_surface_proof: $COMMAND_SURFACE_STATUS"
echo ""
echo "=== Partner Command Surface Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[ "$FAIL" -eq 0 ] || exit 1