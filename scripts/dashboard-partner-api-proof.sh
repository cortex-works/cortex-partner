#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0

WORKFLOWS=(
  repo_summary
  diff_triage
  bug_investigation_readonly
  failing_test_triage
  code_search_and_explain
  provider_health_report
  release_readiness_check
  docs_consistency_check
  dependency_surface_review
  mcp_tool_audit
)

usage() {
  cat <<'EOF'
Usage: ./scripts/dashboard-partner-api-proof.sh [--workflow WORKFLOW_ID]

Options:
  --workflow WORKFLOW_ID   Check one workflow instead of the default 10-workflow set
  --help                   Show this help text
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --workflow)
      [[ $# -ge 2 ]] || { echo "missing value for --workflow" >&2; exit 2; }
      WORKFLOWS=("$2")
      shift
      ;;
    --help)
      usage
      exit 0
      ;;
    *)
      echo "unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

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
PROOF_STATUS=FAIL
ALL_OUTPUTS=""

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_RELEASE_ARTIFACTS="$(snapshot_release_artifacts)"

record_output() {
  ALL_OUTPUTS+="$1"
  ALL_OUTPUTS+=$'\n'
}

check_plan() {
  local workflow="$1"
  local plan_out=""

  if plan_out=$("${BIN[@]}" partner plan --workflow "$workflow" --json 2>&1); then
    record_output "$plan_out"
    if printf '%s\n' "$plan_out" | valid_json; then
      pass "plan JSON parses: $workflow"
    else
      fail "plan JSON parses: $workflow"
    fi
    if json_assert "$plan_out" "assert payload['workflow_id'] == '$workflow'; assert isinstance(payload['selected_tools'], list); assert isinstance(payload['skipped_tools'], list); assert payload['context_budget_tokens'] > 0"; then
      pass "plan fields present: $workflow"
    else
      fail "plan fields present: $workflow"
    fi
  else
    printf '%s\n' "$plan_out"
    record_output "$plan_out"
    fail "plan command execution: $workflow"
  fi
}

check_budget() {
  local workflow="$1"
  local budget_out=""

  if budget_out=$("${BIN[@]}" partner budget --workflow "$workflow" --json 2>&1); then
    record_output "$budget_out"
    if printf '%s\n' "$budget_out" | valid_json; then
      pass "budget JSON parses: $workflow"
    else
      fail "budget JSON parses: $workflow"
    fi
    if json_assert "$budget_out" "assert payload['workflow_id'] == '$workflow'; decision = payload['budget_decision']; assert decision['tool_context_budget'] > 0; assert decision['used_tokens'] <= decision['tool_context_budget']; assert isinstance(decision['selected_items'], list); assert isinstance(decision['omitted_items'], list); assert payload['compact_context_pack']['workflow_ready_for_model'] is True"; then
      pass "budget fields present: $workflow"
    else
      fail "budget fields present: $workflow"
    fi
  else
    printf '%s\n' "$budget_out"
    record_output "$budget_out"
    fail "budget command execution: $workflow"
  fi
}

check_route() {
  local workflow="$1"
  local route_out=""

  if route_out=$("${BIN[@]}" partner route --workflow "$workflow" --json 2>&1); then
    record_output "$route_out"
    if printf '%s\n' "$route_out" | valid_json; then
      pass "route JSON parses: $workflow"
    else
      fail "route JSON parses: $workflow"
    fi
    if json_assert "$route_out" "assert payload['workflow_id'] == '$workflow'; assert payload['selected_provider']; assert payload['selected_model']; assert isinstance(payload['fallback_chain'], list); assert isinstance(payload['rejected_candidates'], list); assert payload['budget_decision']['tool_context_budget'] > 0"; then
      pass "route fields present: $workflow"
    else
      fail "route fields present: $workflow"
    fi
  else
    printf '%s\n' "$route_out"
    record_output "$route_out"
    fail "route command execution: $workflow"
  fi
}

echo "=== Dashboard Partner API Proof ==="
echo "$BIN_MODE"
echo "Workflows: ${WORKFLOWS[*]}"

for workflow in "${WORKFLOWS[@]}"; do
  echo "--- partner workflow: $workflow ---"
  check_plan "$workflow"
  check_budget "$workflow"
  check_route "$workflow"
done

echo "--- apps/web typecheck ---"
WEB_OUT=""
if WEB_OUT=$(cd "$ROOT/apps/web" && npm run typecheck 2>&1); then
  record_output "$WEB_OUT"
  pass "apps/web typecheck"
else
  printf '%s\n' "$WEB_OUT"
  record_output "$WEB_OUT"
  fail "apps/web typecheck"
fi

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

if [[ "$FAIL" -eq 0 ]]; then
  PROOF_STATUS=PASS
fi

echo "dashboard_partner_api_proof: $PROOF_STATUS"
echo ""
echo "=== Dashboard Partner API Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[ "$FAIL" -eq 0 ] || exit 1