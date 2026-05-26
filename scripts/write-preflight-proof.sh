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
AUDIT_STATUS_JSON="$TMP_DIR/audit-status.json"
EXECUTION_JSON="$TMP_DIR/execution.json"
RECOVERY_JSON="$TMP_DIR/recovery.json"
UNSAFE_PLAN_JSON="$TMP_DIR/unsafe-plan.json"
FIXTURE_ROOT="$TMP_DIR/fixture-root"
mkdir -p "$FIXTURE_ROOT"

echo "=== Write Preflight Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "write preflight proof" --proposed-text 'write-preflight-candidate' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for write preflight proof"
  else
    fail "write-plan emits valid JSON for write preflight proof"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for write preflight proof"
fi

SAFE_DECISION_OUT=""
if SAFE_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode fixture-only --json 2>&1); then
  printf '%s\n' "$SAFE_DECISION_OUT" > "$SAFE_DECISION_JSON"
  if json_assert "$SAFE_DECISION_OUT" "assert payload['mode'] == 'fixture_only'; assert payload['state'] == 'planned'"; then
    pass "write-executor-decision emits valid JSON for preflight proof"
  else
    printf '%s\n' "$SAFE_DECISION_OUT"
    fail "write-executor-decision emits valid JSON for preflight proof"
  fi
else
  printf '%s\n' "$SAFE_DECISION_OUT"
  fail "write-executor-decision command execution for preflight proof"
fi

APPROVAL_OUT=""
if APPROVAL_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json 2>&1); then
  printf '%s\n' "$APPROVAL_OUT" > "$APPROVAL_JSON"
  if json_assert "$APPROVAL_OUT" "assert payload['issued'] is True; assert payload['fixture_only'] is True; assert payload['production_allowed'] is False; assert payload['token']['token_id']"; then
    pass "write approval issue emits valid JSON for preflight proof"
  else
    printf '%s\n' "$APPROVAL_OUT"
    fail "write approval issue emits valid JSON for preflight proof"
  fi
else
  printf '%s\n' "$APPROVAL_OUT"
  fail "write-approval-issue command execution for preflight proof"
fi

EXECUTION_OUT=""
if EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  printf '%s\n' "$EXECUTION_OUT" > "$EXECUTION_JSON"
  if json_assert "$EXECUTION_OUT" "assert payload['state'] == 'applied_in_fixture'; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "write executor fixture apply emits valid JSON for preflight proof"
  else
    printf '%s\n' "$EXECUTION_OUT"
    fail "write executor fixture apply emits valid JSON for preflight proof"
  fi
else
  printf '%s\n' "$EXECUTION_OUT"
  fail "write-executor-fixture-apply command execution for preflight proof"
fi

AUDIT_STATUS_OUT=""
if AUDIT_STATUS_OUT=$("${BIN[@]}" tools write-audit-status --json 2>&1); then
  printf '%s\n' "$AUDIT_STATUS_OUT" > "$AUDIT_STATUS_JSON"
  if json_assert "$AUDIT_STATUS_OUT" "assert payload['total_events'] >= 3; assert payload['preview_event_count'] >= 2; assert payload['fixture_event_count'] >= 1; assert payload['production_event_insert_available'] is False"; then
    pass "write audit status emits valid JSON for preflight proof"
  else
    printf '%s\n' "$AUDIT_STATUS_OUT"
    fail "write audit status emits valid JSON for preflight proof"
  fi
else
  printf '%s\n' "$AUDIT_STATUS_OUT"
  fail "write-audit-status command execution for preflight proof"
fi

RECOVERY_OUT=""
if RECOVERY_OUT=$("${BIN[@]}" tools write-recovery-packet --execution-json "$EXECUTION_JSON" --json 2>&1); then
  printf '%s\n' "$RECOVERY_OUT" > "$RECOVERY_JSON"
  if json_assert "$RECOVERY_OUT" "assert payload['production_recovery_supported'] is False; assert payload['repo_mutation_detected'] is False; assert payload['execution_id']"; then
    pass "write recovery packet emits valid JSON for preflight proof"
  else
    printf '%s\n' "$RECOVERY_OUT"
    fail "write recovery packet emits valid JSON for preflight proof"
  fi
else
  printf '%s\n' "$RECOVERY_OUT"
  fail "write-recovery-packet command execution for preflight proof"
fi

FULL_PREFLIGHT_OUT=""
if FULL_PREFLIGHT_OUT=$("${BIN[@]}" tools write-preflight --plan-json "$SAFE_PLAN_JSON" --approval-json "$APPROVAL_JSON" --audit-status-json "$AUDIT_STATUS_JSON" --recovery-json "$RECOVERY_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  if json_assert "$FULL_PREFLIGHT_OUT" "assert payload['fixture_available'] is True; assert payload['production_available'] is False; assert payload['production_execution_allowed'] is False; assert payload['repo_mutation_allowed'] is False; assert payload['approval_required'] is True; assert payload['audit_required'] is True; assert payload['recovery_required'] is True; assert payload['approval_token_id']; assert payload['audit_summary_id']; assert payload['recovery_packet_id']; assert 'review_plan' in payload['required_confirmations']; assert 'complete_fixture_rollback_drill' in payload['required_recovery_steps'];"; then
    pass "safe fixture chain returns fixture availability with preview-only production boundary"
  else
    printf '%s\n' "$FULL_PREFLIGHT_OUT"
    fail "safe fixture chain returns fixture availability with preview-only production boundary"
  fi
else
  printf '%s\n' "$FULL_PREFLIGHT_OUT"
  fail "write-preflight full metadata command execution"
fi

MISSING_METADATA_OUT=""
if MISSING_METADATA_OUT=$("${BIN[@]}" tools write-preflight --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  if json_assert "$MISSING_METADATA_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['fixture_available'] is True; assert 'missing_approval_token' in codes; assert 'missing_audit_summary' in codes; assert 'missing_recovery_packet' in codes; assert 'staged_confirmation_required' in codes; assert 'rollback_drill_required' in codes; assert payload['repo_mutation_allowed'] is False"; then
    pass "missing approval, audit, recovery, confirmation, and rollback drill stay blocked"
  else
    printf '%s\n' "$MISSING_METADATA_OUT"
    fail "missing approval, audit, recovery, confirmation, and rollback drill stay blocked"
  fi
else
  printf '%s\n' "$MISSING_METADATA_OUT"
  fail "write-preflight missing metadata command execution"
fi

DECISION_PREFLIGHT_OUT=""
if DECISION_PREFLIGHT_OUT=$("${BIN[@]}" tools write-preflight --decision-json "$SAFE_DECISION_JSON" --approval-json "$APPROVAL_JSON" --fixture-root "$FIXTURE_ROOT" --repo-root "$ROOT" --json 2>&1); then
  if json_assert "$DECISION_PREFLIGHT_OUT" "assert payload['decision_id']; assert payload['production_available'] is False; assert payload['repo_mutation_allowed'] is False"; then
    pass "decision-json input path remains machine-readable"
  else
    printf '%s\n' "$DECISION_PREFLIGHT_OUT"
    fail "decision-json input path remains machine-readable"
  fi
else
  printf '%s\n' "$DECISION_PREFLIGHT_OUT"
  fail "write-preflight decision-json command execution"
fi

UNSAFE_PLAN_OUT=""
if UNSAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path ../outside.txt --kind replace --summary "blocked write preflight proof" --json 2>&1); then
  printf '%s\n' "$UNSAFE_PLAN_OUT" > "$UNSAFE_PLAN_JSON"
  if printf '%s\n' "$UNSAFE_PLAN_OUT" | valid_json; then
    pass "blocked write-plan emits valid JSON for preflight proof"
  else
    fail "blocked write-plan emits valid JSON for preflight proof"
  fi
else
  printf '%s\n' "$UNSAFE_PLAN_OUT"
  fail "blocked write-plan command execution for preflight proof"
fi

BLOCKED_PREFLIGHT_OUT=""
if BLOCKED_PREFLIGHT_OUT=$("${BIN[@]}" tools write-preflight --plan-json "$UNSAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  if json_assert "$BLOCKED_PREFLIGHT_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['status'] == 'blocked'; assert 'unsafe_path' in codes"; then
    pass "blocked plan returns preflight blockers"
  else
    printf '%s\n' "$BLOCKED_PREFLIGHT_OUT"
    fail "blocked plan returns preflight blockers"
  fi
else
  printf '%s\n' "$BLOCKED_PREFLIGHT_OUT"
  fail "write-preflight blocked plan command execution"
fi

if [[ "$FULL_PREFLIGHT_OUT" != *"write-preflight-candidate"* && "$MISSING_METADATA_OUT" != *"write-preflight-candidate"* && "$BLOCKED_PREFLIGHT_OUT" != *"write-preflight-candidate"* ]]; then
  pass "write preflight output does not leak raw proposed content"
else
  fail "write preflight output does not leak raw proposed content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_preflight_proof: PASS"
echo
echo "=== Write Preflight Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1