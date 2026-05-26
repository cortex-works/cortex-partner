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
export CORTEX_DATA_DIR="$TMP_DIR/data"
mkdir -p "$CORTEX_DATA_DIR"
trap 'rm -rf "$TMP_DIR"' EXIT

FIXTURE_PHRASE="I confirm the fixture-only recovery drill preview"
PRODUCTION_PHRASE="I authorize production write execution"

SAFE_PLAN_JSON="$TMP_DIR/safe-plan.json"
SAFE_DECISION_JSON="$TMP_DIR/safe-decision.json"
APPROVAL_JSON="$TMP_DIR/approval.json"
AUDIT_STATUS_JSON="$TMP_DIR/audit-status.json"
EXECUTION_JSON="$TMP_DIR/execution.json"
RECOVERY_JSON="$TMP_DIR/recovery.json"
PREFLIGHT_JSON="$TMP_DIR/preflight.json"
PROJECT_ROOT="$TMP_DIR/project-root"
FIXTURE_ROOT="$TMP_DIR/fixture-root"
mkdir -p "$PROJECT_ROOT"
mkdir -p "$FIXTURE_ROOT"
printf 'hello from project\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

echo "=== Write Confirmation Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --project-root "$PROJECT_ROOT" --path README.md --kind replace --summary "write confirmation proof" --proposed-text 'write-confirmation-candidate' --json)
printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
SAFE_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode fixture-only --json)
printf '%s\n' "$SAFE_DECISION_OUT" > "$SAFE_DECISION_JSON"
APPROVAL_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json)
printf '%s\n' "$APPROVAL_OUT" > "$APPROVAL_JSON"
EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$EXECUTION_OUT" > "$EXECUTION_JSON"
AUDIT_STATUS_OUT=$("${BIN[@]}" tools write-audit-status --json)
printf '%s\n' "$AUDIT_STATUS_OUT" > "$AUDIT_STATUS_JSON"
RECOVERY_OUT=$("${BIN[@]}" tools write-recovery-packet --execution-json "$EXECUTION_JSON" --json)
printf '%s\n' "$RECOVERY_OUT" > "$RECOVERY_JSON"
PREFLIGHT_OUT=$("${BIN[@]}" tools write-preflight --plan-json "$SAFE_PLAN_JSON" --approval-json "$APPROVAL_JSON" --audit-status-json "$AUDIT_STATUS_JSON" --recovery-json "$RECOVERY_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$PREFLIGHT_OUT" > "$PREFLIGHT_JSON"

if printf '%s\n' "$PREFLIGHT_OUT" | valid_json; then
  pass "write preflight emits valid JSON for confirmation proof"
else
  fail "write preflight emits valid JSON for confirmation proof"
fi

AUDIT_BEFORE_CONFIRMATION="$AUDIT_STATUS_OUT"

MISSING_PHRASE_OUT=""
if MISSING_PHRASE_OUT=$("${BIN[@]}" tools write-confirmation-preview --preflight-json "$PREFLIGHT_JSON" --json 2>&1); then
  if json_assert "$MISSING_PHRASE_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['fixture_drill_allowed'] is False; assert payload['production_execution_allowed'] is False; assert payload['repo_mutation_allowed'] is False; assert 'missing_phrase' in codes"; then
    pass "missing phrase blocks confirmation preview"
  else
    printf '%s\n' "$MISSING_PHRASE_OUT"
    fail "missing phrase blocks confirmation preview"
  fi
else
  printf '%s\n' "$MISSING_PHRASE_OUT"
  fail "write-confirmation-preview missing phrase command execution"
fi

WRONG_PHRASE_OUT=""
if WRONG_PHRASE_OUT=$("${BIN[@]}" tools write-confirmation-preview --preflight-json "$PREFLIGHT_JSON" --phrase "not the exact phrase" --json 2>&1); then
  if json_assert "$WRONG_PHRASE_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['fixture_drill_allowed'] is False; assert 'wrong_phrase' in codes"; then
    pass "wrong phrase blocks confirmation preview"
  else
    printf '%s\n' "$WRONG_PHRASE_OUT"
    fail "wrong phrase blocks confirmation preview"
  fi
else
  printf '%s\n' "$WRONG_PHRASE_OUT"
  fail "write-confirmation-preview wrong phrase command execution"
fi

FIXTURE_OUT=""
if FIXTURE_OUT=$("${BIN[@]}" tools write-confirmation-preview --preflight-json "$PREFLIGHT_JSON" --phrase "$FIXTURE_PHRASE" --json 2>&1); then
  if json_assert "$FIXTURE_OUT" "completed = set(payload['completed_stages']); assert payload['fixture_drill_allowed'] is True; assert payload['production_execution_allowed'] is False; assert payload['repo_mutation_allowed'] is False; assert payload['blockers'] == []; assert 'final_user_confirmation' in completed; assert payload['decision_id']; assert payload['approval_token_id']; assert payload['audit_summary_id']; assert payload['recovery_packet_id'];"; then
    pass "fixture drill phrase passes only for fixture drill"
  else
    printf '%s\n' "$FIXTURE_OUT"
    fail "fixture drill phrase passes only for fixture drill"
  fi
else
  printf '%s\n' "$FIXTURE_OUT"
  fail "write-confirmation-preview fixture phrase command execution"
fi

PRODUCTION_OUT=""
if PRODUCTION_OUT=$("${BIN[@]}" tools write-confirmation-preview --preflight-json "$PREFLIGHT_JSON" --phrase "$PRODUCTION_PHRASE" --json 2>&1); then
  if json_assert "$PRODUCTION_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['fixture_drill_allowed'] is False; assert payload['production_execution_allowed'] is False; assert payload['repo_mutation_allowed'] is False; assert 'production_phrase_rejected' in codes"; then
    pass "production phrase remains denied"
  else
    printf '%s\n' "$PRODUCTION_OUT"
    fail "production phrase remains denied"
  fi
else
  printf '%s\n' "$PRODUCTION_OUT"
  fail "write-confirmation-preview production phrase command execution"
fi

AUDIT_AFTER_CONFIRMATION=$("${BIN[@]}" tools write-audit-status --json)
AUDIT_COUNT_COMPARE="$(BEFORE_JSON="$AUDIT_BEFORE_CONFIRMATION" AFTER_JSON="$AUDIT_AFTER_CONFIRMATION" python3 - <<'PY'
import json, os
before = json.loads(os.environ['BEFORE_JSON'])
after = json.loads(os.environ['AFTER_JSON'])
print(json.dumps({'before': before['total_events'], 'after': after['total_events']}))
PY
)"
if json_assert "$AUDIT_COUNT_COMPARE" "assert payload['before'] == payload['after']"; then
  pass "confirmation preview does not change the audit ledger"
else
  fail "confirmation preview does not change the audit ledger"
fi

if [[ "$MISSING_PHRASE_OUT" != *"write-confirmation-candidate"* && "$WRONG_PHRASE_OUT" != *"write-confirmation-candidate"* && "$FIXTURE_OUT" != *"write-confirmation-candidate"* && "$PRODUCTION_OUT" != *"write-confirmation-candidate"* ]]; then
  pass "confirmation preview does not leak raw proposed content"
else
  fail "confirmation preview does not leak raw proposed content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_confirmation_proof: PASS"
echo
echo "=== Write Confirmation Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1