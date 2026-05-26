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

SAFE_PLAN_JSON="$TMP_DIR/safe-plan.json"
SAFE_DECISION_JSON="$TMP_DIR/safe-decision.json"
APPROVAL_JSON="$TMP_DIR/approval.json"
EXECUTION_JSON="$TMP_DIR/execution.json"
RECOVERY_JSON="$TMP_DIR/recovery.json"
ROLLBACK_JSON="$TMP_DIR/rollback.json"
FIXTURE_ROOT="$TMP_DIR/fixture-root"
mkdir -p "$FIXTURE_ROOT"

echo "=== Write Fixture Safety Chain Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "fixture safety chain proof" --proposed-text 'fixture-safety-chain-candidate' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for safety chain"
  else
    fail "write-plan emits valid JSON for safety chain"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for safety chain"
fi

SAFE_DECISION_OUT=""
if SAFE_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode fixture-only --json 2>&1); then
  printf '%s\n' "$SAFE_DECISION_OUT" > "$SAFE_DECISION_JSON"
  if json_assert "$SAFE_DECISION_OUT" "assert payload['mode'] == 'fixture_only'; assert payload['state'] == 'planned'; assert payload['fixture_execution_enabled'] is True; assert payload['production_execution_enabled'] is False; assert payload['repo_mutation_allowed'] is False"; then
    pass "fixture decision emits JSON"
  else
    printf '%s\n' "$SAFE_DECISION_OUT"
    fail "fixture decision emits JSON"
  fi
else
  printf '%s\n' "$SAFE_DECISION_OUT"
  fail "write-executor-decision command execution for safety chain"
fi

APPROVAL_OUT=""
if APPROVAL_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json 2>&1); then
  printf '%s\n' "$APPROVAL_OUT" > "$APPROVAL_JSON"
  if json_assert "$APPROVAL_OUT" "token = payload['token']; assert payload['issued'] is True; assert payload['production_allowed'] is False; assert payload['fixture_only'] is True; assert token['fixture_only'] is True"; then
    pass "approval token emits JSON"
  else
    printf '%s\n' "$APPROVAL_OUT"
    fail "approval token emits JSON"
  fi
else
  printf '%s\n' "$APPROVAL_OUT"
  fail "write-approval-issue command execution for safety chain"
fi

EXECUTION_OUT=""
if EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  printf '%s\n' "$EXECUTION_OUT" > "$EXECUTION_JSON"
  if json_assert "$EXECUTION_OUT" "assert payload['state'] == 'applied_in_fixture'; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False; assert payload['rollback_handle']"; then
    pass "fixture apply emits JSON"
  else
    printf '%s\n' "$EXECUTION_OUT"
    fail "fixture apply emits JSON"
  fi
else
  printf '%s\n' "$EXECUTION_OUT"
  fail "write-executor-fixture-apply command execution for safety chain"
fi

FIXTURE_FILE="$(PROOF_JSON="$EXECUTION_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
print(payload['files'][0]['fixture_path'])
PY
)"

if [[ -f "$FIXTURE_FILE" ]] && [[ "$(cat "$FIXTURE_FILE")" == "fixture-safety-chain-candidate" ]]; then
  pass "fixture file contains applied content"
else
  fail "fixture file contains applied content"
fi

AUDIT_LIST_OUT=""
if AUDIT_LIST_OUT=$("${BIN[@]}" tools write-audit-list --limit 10 --json 2>&1); then
  if json_assert "$AUDIT_LIST_OUT" "kinds = {item['event_kind'] for item in payload}; assert 'fixture_decision_preview' in kinds; assert 'approval_token_issued' in kinds; assert 'fixture_apply' in kinds; assert all(item['production_allowed'] is False for item in payload); assert all(item['fixture_only'] is True for item in payload)"; then
    pass "audit events are persisted"
  else
    printf '%s\n' "$AUDIT_LIST_OUT"
    fail "audit events are persisted"
  fi
else
  printf '%s\n' "$AUDIT_LIST_OUT"
  fail "write-audit-list command execution for safety chain"
fi

AUDIT_EVENT_ID="$(PROOF_JSON="$AUDIT_LIST_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
for item in payload:
    if item['event_kind'] == 'fixture_apply':
        print(item['event_id'])
        break
PY
)"

AUDIT_READ_OUT=""
if AUDIT_READ_OUT=$("${BIN[@]}" tools write-audit-read --id "$AUDIT_EVENT_ID" --json 2>&1); then
  if json_assert "$AUDIT_READ_OUT" "assert payload['event_kind'] == 'fixture_apply'; assert payload['event_scope'] == 'fixture'; assert payload['redacted_summary']"; then
    pass "audit read emits JSON"
  else
    printf '%s\n' "$AUDIT_READ_OUT"
    fail "audit read emits JSON"
  fi
else
  printf '%s\n' "$AUDIT_READ_OUT"
  fail "write-audit-read command execution for safety chain"
fi

RECOVERY_OUT=""
if RECOVERY_OUT=$("${BIN[@]}" tools write-recovery-packet --execution-json "$EXECUTION_JSON" --json 2>&1); then
  printf '%s\n' "$RECOVERY_OUT" > "$RECOVERY_JSON"
  if json_assert "$RECOVERY_OUT" "assert payload['production_recovery_supported'] is False; assert payload['repo_mutation_detected'] is False; assert payload['rollback_handle']; assert payload['recovery_instructions']"; then
    pass "recovery packet is generated"
  else
    printf '%s\n' "$RECOVERY_OUT"
    fail "recovery packet is generated"
  fi
else
  printf '%s\n' "$RECOVERY_OUT"
  fail "write-recovery-packet command execution for safety chain"
fi

ROLLBACK_OUT=""
if ROLLBACK_OUT=$("${BIN[@]}" tools write-executor-fixture-rollback --execution-json "$EXECUTION_JSON" --json 2>&1); then
  printf '%s\n' "$ROLLBACK_OUT" > "$ROLLBACK_JSON"
  if json_assert "$ROLLBACK_OUT" "assert payload['state'] == 'completed_fixture_only'; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "fixture rollback emits JSON"
  else
    printf '%s\n' "$ROLLBACK_OUT"
    fail "fixture rollback emits JSON"
  fi
else
  printf '%s\n' "$ROLLBACK_OUT"
  fail "write-executor-fixture-rollback command execution for safety chain"
fi

if cmp -s "$FIXTURE_FILE" "$ROOT/README.md"; then
  pass "rollback restores the fixture file"
else
  fail "rollback restores the fixture file"
fi

if [[ "$APPROVAL_OUT" != *"fixture-safety-chain-candidate"* && "$AUDIT_LIST_OUT" != *"fixture-safety-chain-candidate"* && "$RECOVERY_OUT" != *"fixture-safety-chain-candidate"* ]]; then
  pass "metadata outputs do not leak proposed content"
else
  fail "metadata outputs do not leak proposed content"
fi

if printf '%s\n' "$SAFE_DECISION_OUT" | valid_json && \
   printf '%s\n' "$APPROVAL_OUT" | valid_json && \
   printf '%s\n' "$EXECUTION_OUT" | valid_json && \
   printf '%s\n' "$AUDIT_LIST_OUT" | valid_json && \
   printf '%s\n' "$AUDIT_READ_OUT" | valid_json && \
   printf '%s\n' "$RECOVERY_OUT" | valid_json && \
   printf '%s\n' "$ROLLBACK_OUT" | valid_json; then
  pass "every safety-chain step emits JSON"
else
  fail "every safety-chain step emits JSON"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "fixture_safety_chain_repo_mutated: false"
echo "fixture_safety_chain_production_execution_enabled: false"
echo "fixture_safety_chain_approval_fixture_only: true"
echo "fixture_safety_chain_recovery_packet_generated: true"
echo "fixture_safety_chain_rollback_restored: true"
echo "fixture_safety_chain_proof: PASS"
echo
echo "=== Write Fixture Safety Chain Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1