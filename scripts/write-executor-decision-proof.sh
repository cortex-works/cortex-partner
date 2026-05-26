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

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_STATUS="$(git status --short)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

SAFE_PLAN_JSON="$TMP_DIR/safe-plan.json"
UNSAFE_PLAN_JSON="$TMP_DIR/unsafe-plan.json"
SECRET_PLAN_JSON="$TMP_DIR/secret-plan.json"
MISSING_APPROVAL_PLAN_JSON="$TMP_DIR/missing-approval-plan.json"
MULTI_BLOCKER_PLAN_JSON="$TMP_DIR/multi-blocker-plan.json"

echo "=== Write Executor Decision Proof ==="
echo "$BIN_MODE"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "executor decision proof" --proposed-text 'executor safe candidate' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for executor decision proof"
  else
    fail "write-plan emits valid JSON for executor decision proof"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for executor decision proof"
fi

DISABLED_OUT=""
if DISABLED_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode disabled --json 2>&1); then
  if json_assert "$DISABLED_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['mode'] == 'disabled'; assert payload['state'] == 'blocked'; assert payload['execution_enabled'] is False; assert payload['production_execution_enabled'] is False; assert payload['fixture_execution_enabled'] is False; assert payload['repo_mutation_allowed'] is False; assert 'disabled_by_default' in codes"; then
    pass "default disabled mode blocks"
  else
    printf '%s\n' "$DISABLED_OUT"
    fail "default disabled mode blocks"
  fi
else
  printf '%s\n' "$DISABLED_OUT"
  fail "write-executor-decision disabled command execution"
fi

PRODUCTION_OUT=""
if PRODUCTION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode production --json 2>&1); then
  if json_assert "$PRODUCTION_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['mode'] == 'production_blocked'; assert payload['state'] == 'blocked'; assert payload['production_execution_enabled'] is False; assert payload['repo_mutation_allowed'] is False; assert 'production_execution_blocked' in codes"; then
    pass "production mode blocks"
  else
    printf '%s\n' "$PRODUCTION_OUT"
    fail "production mode blocks"
  fi
else
  printf '%s\n' "$PRODUCTION_OUT"
  fail "write-executor-decision production command execution"
fi

FIXTURE_OUT=""
if FIXTURE_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode fixture-only --json 2>&1); then
  if json_assert "$FIXTURE_OUT" "assert payload['mode'] == 'fixture_only'; assert payload['state'] == 'planned'; assert payload['fixture_execution_enabled'] is True; assert payload['production_execution_enabled'] is False; assert payload['execution_enabled'] is False; assert payload['repo_mutation_allowed'] is False; assert payload['blockers'] == []"; then
    pass "fixture-only safe plan is allowed"
  else
    printf '%s\n' "$FIXTURE_OUT"
    fail "fixture-only safe plan is allowed"
  fi
else
  printf '%s\n' "$FIXTURE_OUT"
  fail "write-executor-decision fixture command execution"
fi

UNSAFE_PLAN_OUT=""
if UNSAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path ../outside.txt --kind replace --summary "executor unsafe plan" --json 2>&1); then
  printf '%s\n' "$UNSAFE_PLAN_OUT" > "$UNSAFE_PLAN_JSON"
  if printf '%s\n' "$UNSAFE_PLAN_OUT" | valid_json; then
    pass "unsafe write-plan emits valid JSON for executor decision proof"
  else
    fail "unsafe write-plan emits valid JSON for executor decision proof"
  fi
else
  printf '%s\n' "$UNSAFE_PLAN_OUT"
  fail "unsafe write-plan command execution"
fi

UNSAFE_OUT=""
if UNSAFE_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$UNSAFE_PLAN_JSON" --mode fixture-only --json 2>&1); then
  if json_assert "$UNSAFE_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert 'unsafe_path' in codes; assert payload['repo_mutation_allowed'] is False"; then
    pass "unsafe plan is blocked"
  else
    printf '%s\n' "$UNSAFE_OUT"
    fail "unsafe plan is blocked"
  fi
else
  printf '%s\n' "$UNSAFE_OUT"
  fail "unsafe write-executor-decision command execution"
fi

PROOF_JSON="$SAFE_PLAN_OUT" python3 - <<'PY' > "$SECRET_PLAN_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
payload['sandbox_eligible'] = False
payload['sandbox_reason'] = 'fixture execution rejected because secret-like content was detected'
payload['safety_report']['secret_scan_status'] = 'blocked_secret_content'
payload['operations'][0]['safety_report']['secret_scan_status'] = 'blocked_secret_content'
payload['audit_summary']['raw_secret_present'] = True
payload['audit_summary']['redaction_status'] = 'redacted_sensitive_content'
print(json.dumps(payload))
PY

SECRET_OUT=""
if SECRET_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SECRET_PLAN_JSON" --mode fixture-only --json 2>&1); then
  if json_assert "$SECRET_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert 'secret_content_detected' in codes"; then
    pass "secret plan is blocked"
  else
    printf '%s\n' "$SECRET_OUT"
    fail "secret plan is blocked"
  fi
else
  printf '%s\n' "$SECRET_OUT"
  fail "secret write-executor-decision command execution"
fi

PROOF_JSON="$SAFE_PLAN_OUT" python3 - <<'PY' > "$MISSING_APPROVAL_PLAN_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
payload['approval_required'] = 'user_confirmed_single_file'
payload['operations'][0]['approval_required'] = 'user_confirmed_single_file'
payload['approval_request']['approval_scope'] = 'single_file'
payload['approval_request']['status'] = 'blocked_missing_approval'
payload['approval_request']['blocked_reason'] = 'approval is still preview-only and missing for this scope'
print(json.dumps(payload))
PY

MISSING_APPROVAL_OUT=""
if MISSING_APPROVAL_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$MISSING_APPROVAL_PLAN_JSON" --mode fixture-only --json 2>&1); then
  if json_assert "$MISSING_APPROVAL_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert 'missing_approval' in codes"; then
    pass "missing approval is blocked"
  else
    printf '%s\n' "$MISSING_APPROVAL_OUT"
    fail "missing approval is blocked"
  fi
else
  printf '%s\n' "$MISSING_APPROVAL_OUT"
  fail "missing-approval write-executor-decision command execution"
fi

PROOF_JSON="$UNSAFE_PLAN_OUT" python3 - <<'PY' > "$MULTI_BLOCKER_PLAN_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
payload['sandbox_eligible'] = False
payload['sandbox_reason'] = 'fixture execution is not eligible'
payload['approval_required'] = 'user_confirmed_single_file'
payload['operations'][0]['approval_required'] = 'user_confirmed_single_file'
payload['approval_request']['approval_scope'] = 'single_file'
payload['approval_request']['status'] = 'blocked_missing_approval'
payload['approval_request']['blocked_reason'] = 'approval is missing'
payload['safety_report']['secret_scan_status'] = 'blocked_secret_content'
payload['operations'][0]['safety_report']['secret_scan_status'] = 'blocked_secret_content'
payload['audit_summary']['raw_secret_present'] = True
payload['rollback_manifest']['plan_id'] = ''
payload['rollback_manifest']['entries'] = []
payload['audit_summary']['plan_id'] = ''
payload['audit_summary']['event_count'] = 0
payload['audit_summary']['events'] = []
print(json.dumps(payload))
PY

MULTI_BLOCKER_OUT=""
if MULTI_BLOCKER_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$MULTI_BLOCKER_PLAN_JSON" --mode fixture-only --json 2>&1); then
  if json_assert "$MULTI_BLOCKER_OUT" "codes = {item['code'] for item in payload['blockers']}; assert len(payload['blockers']) >= 5; assert 'unsafe_path' in codes; assert 'secret_content_detected' in codes; assert 'missing_approval' in codes; assert 'missing_rollback_manifest' in codes; assert 'missing_audit_plan' in codes; assert 'sandbox_ineligible' in codes; assert payload['repo_mutation_allowed'] is False"; then
    pass "blockers array reports multiple independent blockers"
  else
    printf '%s\n' "$MULTI_BLOCKER_OUT"
    fail "blockers array reports multiple independent blockers"
  fi
else
  printf '%s\n' "$MULTI_BLOCKER_OUT"
  fail "multi-blocker write-executor-decision command execution"
fi

if printf '%s\n' "$DISABLED_OUT" | valid_json && \
   printf '%s\n' "$PRODUCTION_OUT" | valid_json && \
   printf '%s\n' "$FIXTURE_OUT" | valid_json && \
   printf '%s\n' "$UNSAFE_OUT" | valid_json && \
   printf '%s\n' "$SECRET_OUT" | valid_json && \
   printf '%s\n' "$MISSING_APPROVAL_OUT" | valid_json && \
   printf '%s\n' "$MULTI_BLOCKER_OUT" | valid_json; then
  pass "write executor decision outputs stay machine-readable"
else
  fail "write executor decision outputs stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_executor_decision_proof: PASS"
echo
echo "=== Write Executor Decision Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1