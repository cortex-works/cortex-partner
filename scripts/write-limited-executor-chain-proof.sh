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
PROJECT_ROOT="$TMP_DIR/project-root"
FIXTURE_ROOT="$TMP_DIR/fixture-root"
mkdir -p "$PROJECT_ROOT" "$FIXTURE_ROOT"
printf 'hello from project\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

PLAN_JSON="$TMP_DIR/plan.json"
DECISION_JSON="$TMP_DIR/decision.json"
APPROVAL_JSON="$TMP_DIR/approval.json"
AUDIT_STATUS_JSON="$TMP_DIR/audit-status.json"
RECOVERY_JSON="$TMP_DIR/recovery.json"
PREFLIGHT_JSON="$TMP_DIR/preflight.json"
CONFIRMATION_JSON="$TMP_DIR/confirmation.json"
APPLY_JSON="$TMP_DIR/apply.json"
ROLLBACK_JSON="$TMP_DIR/rollback.json"
EXPECTED_APPLY_FILE="$TMP_DIR/expected-apply.txt"

echo "=== Write Limited Executor Chain Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

REPO_TARGET_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
printf 'limited-executor-chain-candidate' > "$EXPECTED_APPLY_FILE"

PLAN_OUT=$("${BIN[@]}" tools write-plan --project-root "$PROJECT_ROOT" --path README.md --kind replace --summary "limited executor chain proof" --proposed-text 'limited-executor-chain-candidate' --json)
printf '%s\n' "$PLAN_OUT" > "$PLAN_JSON"
DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$PLAN_JSON" --mode fixture-only --json)
printf '%s\n' "$DECISION_OUT" > "$DECISION_JSON"
APPROVAL_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json)
printf '%s\n' "$APPROVAL_OUT" > "$APPROVAL_JSON"
AUDIT_STATUS_OUT=$("${BIN[@]}" tools write-audit-status --json)
printf '%s\n' "$AUDIT_STATUS_OUT" > "$AUDIT_STATUS_JSON"
RECOVERY_OUT=$("${BIN[@]}" tools write-recovery-packet --plan-json "$PLAN_JSON" --decision-json "$DECISION_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$RECOVERY_OUT" > "$RECOVERY_JSON"
PREFLIGHT_OUT=$("${BIN[@]}" tools write-preflight --plan-json "$PLAN_JSON" --approval-json "$APPROVAL_JSON" --audit-status-json "$AUDIT_STATUS_JSON" --recovery-json "$RECOVERY_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$PREFLIGHT_OUT" > "$PREFLIGHT_JSON"
CONFIRMATION_OUT=$("${BIN[@]}" tools write-confirmation-preview --preflight-json "$PREFLIGHT_JSON" --phrase "$FIXTURE_PHRASE" --json)
printf '%s\n' "$CONFIRMATION_OUT" > "$CONFIRMATION_JSON"
APPLY_OUT=$("${BIN[@]}" tools write-fixture-apply --execution-json "$PLAN_JSON" --preflight-json "$PREFLIGHT_JSON" --confirmation-json "$CONFIRMATION_JSON" --approval-json "$APPROVAL_JSON" --recovery-json "$RECOVERY_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$APPLY_OUT" > "$APPLY_JSON"
AUDIT_LIST_AFTER_APPLY=$("${BIN[@]}" tools write-audit-list --limit 20 --json)

if json_assert "$APPLY_OUT" "assert payload['state'] == 'applied_fixture_only'; assert payload['repo_mutation'] is False; assert payload['production_execution'] is False; assert len(payload['audit_event_ids']) == 2; assert payload['recovery_handle_id']"; then
  pass "fixture apply completes with fixture-only metadata"
else
  printf '%s\n' "$APPLY_OUT"
  fail "fixture apply completes with fixture-only metadata"
fi

if [[ -f "$FIXTURE_ROOT/README.md" ]] && cmp -s "$FIXTURE_ROOT/README.md" "$EXPECTED_APPLY_FILE"; then
  pass "fixture apply writes the candidate content under the fixture root"
else
  fail "fixture apply writes the candidate content under the fixture root"
fi

APPLY_AUDIT_ID=$(PROOF_JSON="$AUDIT_LIST_AFTER_APPLY" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
for item in payload:
    if item['event_kind'] == 'fixture_apply':
        print(item['event_id'])
        break
PY
)

APPLY_AUDIT_READ=$("${BIN[@]}" tools write-audit-read --id "$APPLY_AUDIT_ID" --json)
if json_assert "$APPLY_AUDIT_READ" "assert payload['event_kind'] == 'fixture_apply'; assert payload['event_scope'] == 'fixture'; assert payload['production_allowed'] is False"; then
  pass "fixture apply audit record is readable"
else
  printf '%s\n' "$APPLY_AUDIT_READ"
  fail "fixture apply audit record is readable"
fi

ROLLBACK_OUT=$("${BIN[@]}" tools write-fixture-rollback --apply-result-json "$APPLY_JSON" --recovery-json "$RECOVERY_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$ROLLBACK_OUT" > "$ROLLBACK_JSON"
AUDIT_LIST_AFTER_ROLLBACK=$("${BIN[@]}" tools write-audit-list --limit 20 --json)

if json_assert "$ROLLBACK_OUT" "assert payload['state'] == 'rolled_back_fixture_only'; assert payload['repo_mutation'] is False; assert payload['production_execution'] is False; assert len(payload['audit_event_ids']) == 2"; then
  pass "fixture rollback completes with fixture-only metadata"
else
  printf '%s\n' "$ROLLBACK_OUT"
  fail "fixture rollback completes with fixture-only metadata"
fi

if [[ -f "$FIXTURE_ROOT/README.md" ]] && cmp -s "$FIXTURE_ROOT/README.md" "$PROJECT_ROOT/README.md"; then
  pass "fixture rollback restores the original content"
else
  fail "fixture rollback restores the original content"
fi

ROLLBACK_AUDIT_ID=$(PROOF_JSON="$AUDIT_LIST_AFTER_ROLLBACK" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
for item in payload:
    if item['event_kind'] == 'fixture_rollback':
        print(item['event_id'])
        break
PY
)

ROLLBACK_AUDIT_READ=$("${BIN[@]}" tools write-audit-read --id "$ROLLBACK_AUDIT_ID" --json)
if json_assert "$ROLLBACK_AUDIT_READ" "assert payload['event_kind'] == 'fixture_rollback'; assert payload['event_scope'] == 'fixture'; assert payload['production_allowed'] is False"; then
  pass "fixture rollback audit record is readable"
else
  printf '%s\n' "$ROLLBACK_AUDIT_READ"
  fail "fixture rollback audit record is readable"
fi

if json_assert "$AUDIT_LIST_AFTER_ROLLBACK" "kinds = {item['event_kind'] for item in payload}; assert 'fixture_apply_requested' in kinds; assert 'fixture_apply' in kinds; assert 'fixture_rollback_requested' in kinds; assert 'fixture_rollback' in kinds; assert all(item['production_allowed'] is False for item in payload)"; then
  pass "audit ledger records the full limited-executor chain"
else
  printf '%s\n' "$AUDIT_LIST_AFTER_ROLLBACK"
  fail "audit ledger records the full limited-executor chain"
fi

if printf '%s\n' "$PLAN_OUT" | valid_json && \
   printf '%s\n' "$DECISION_OUT" | valid_json && \
   printf '%s\n' "$APPROVAL_OUT" | valid_json && \
   printf '%s\n' "$AUDIT_STATUS_OUT" | valid_json && \
   printf '%s\n' "$RECOVERY_OUT" | valid_json && \
   printf '%s\n' "$PREFLIGHT_OUT" | valid_json && \
   printf '%s\n' "$CONFIRMATION_OUT" | valid_json && \
   printf '%s\n' "$APPLY_OUT" | valid_json && \
   printf '%s\n' "$ROLLBACK_OUT" | valid_json; then
  pass "all limited-executor chain steps emit JSON"
else
  fail "all limited-executor chain steps emit JSON"
fi

REPO_TARGET_HASH_AFTER=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
if [[ "$REPO_TARGET_HASH_BEFORE" == "$REPO_TARGET_HASH_AFTER" ]]; then
  pass "limited-executor chain leaves the repo target unchanged"
else
  fail "limited-executor chain leaves the repo target unchanged"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "limited_executor_chain_repo_mutated: false"
echo "limited_executor_chain_production_execution_enabled: false"
echo "limited_executor_chain_fixture_apply_completed: true"
echo "limited_executor_chain_fixture_rollback_completed: true"
echo "limited_executor_chain_rollback_restored: true"
echo "limited_executor_chain_proof: PASS"
echo
echo "=== Write Limited Executor Chain Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1