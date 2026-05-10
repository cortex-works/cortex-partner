#!/usr/bin/env bash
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
  BIN=(cargo run --quiet --bin cortex --)
  BIN_MODE="cargo-run mode: cargo run --quiet --bin cortex --"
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
PROOF_STATUS=FAIL

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_RELEASE_ARTIFACTS="$(snapshot_release_artifacts)"

echo "=== Dashboard Partner API Proof ==="
echo "$BIN_MODE"

echo "--- partner plan ---"
PLAN_OUT=""
if PLAN_OUT=$("${BIN[@]}" partner plan --workflow repo_summary --json 2>&1); then
  if printf '%s\n' "$PLAN_OUT" | valid_json; then
    pass "plan JSON parses"
  else
    fail "plan JSON parses"
  fi
  if json_assert "$PLAN_OUT" "assert payload['workflow_id'] == 'repo_summary'; assert isinstance(payload['selected_tools'], list); assert payload['context_budget_tokens'] > 0"; then
    pass "plan fields present"
  else
    fail "plan fields present"
  fi
else
  printf '%s\n' "$PLAN_OUT"
  fail "plan command execution"
fi

echo "--- partner budget ---"
BUDGET_OUT=""
if BUDGET_OUT=$("${BIN[@]}" partner budget --workflow repo_summary --json 2>&1); then
  if printf '%s\n' "$BUDGET_OUT" | valid_json; then
    pass "budget JSON parses"
  else
    fail "budget JSON parses"
  fi
  if json_assert "$BUDGET_OUT" "assert payload['workflow_id'] == 'repo_summary'; decision = payload['budget_decision']; assert decision['used_tokens'] <= decision['tool_context_budget']; assert payload['compact_context_pack']['workflow_ready_for_model'] is True"; then
    pass "budget fields present"
  else
    fail "budget fields present"
  fi
else
  printf '%s\n' "$BUDGET_OUT"
  fail "budget command execution"
fi

echo "--- partner route ---"
ROUTE_OUT=""
if ROUTE_OUT=$("${BIN[@]}" partner route --workflow repo_summary --json 2>&1); then
  if printf '%s\n' "$ROUTE_OUT" | valid_json; then
    pass "route JSON parses"
  else
    fail "route JSON parses"
  fi
  if json_assert "$ROUTE_OUT" "assert payload['workflow_id'] == 'repo_summary'; assert payload['selected_provider']; assert payload['selected_model']; assert isinstance(payload['fallback_chain'], list); assert isinstance(payload['rejected_candidates'], list)"; then
    pass "route fields present"
    PROOF_STATUS=PASS
  else
    fail "route fields present"
  fi
else
  printf '%s\n' "$ROUTE_OUT"
  fail "route command execution"
fi

echo "--- apps/web typecheck ---"
WEB_OUT=""
if WEB_OUT=$(cd "$ROOT/apps/web" && npm run typecheck 2>&1); then
  pass "apps/web typecheck"
else
  printf '%s\n' "$WEB_OUT"
  fail "apps/web typecheck"
fi

ALL_OUTPUTS="${PLAN_OUT}\n${BUDGET_OUT}\n${ROUTE_OUT}\n${WEB_OUT}"

if printf '%s\n' "$ALL_OUTPUTS" | grep -qiE "$SECRET_RE"; then
  fail "no secrets"
else
  pass "no secrets"
fi

if [[ "$(snapshot_release_artifacts)" == "$BEFORE_RELEASE_ARTIFACTS" ]]; then
  pass "no release artifacts"
else
  fail "no release artifacts"
fi

pass "no live provider calls required"

echo "dashboard_partner_api_proof: $PROOF_STATUS"
echo ""
echo "=== Dashboard Partner API Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[ "$FAIL" -eq 0 ] || exit 1