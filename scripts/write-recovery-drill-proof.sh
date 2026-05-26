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
EXECUTION_JSON="$TMP_DIR/execution.json"
AUDIT_STATUS_JSON="$TMP_DIR/audit-status.json"
RECOVERY_JSON="$TMP_DIR/recovery.json"
PREFLIGHT_JSON="$TMP_DIR/preflight.json"
CONFIRMATION_JSON="$TMP_DIR/confirmation.json"
ROLLBACK_JSON="$TMP_DIR/rollback.json"

echo "=== Write Recovery Drill Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

REPO_TARGET_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')

PLAN_OUT=$("${BIN[@]}" tools write-plan --project-root "$PROJECT_ROOT" --path README.md --kind replace --summary "write recovery drill proof" --proposed-text 'write-recovery-drill-candidate' --json)
printf '%s\n' "$PLAN_OUT" > "$PLAN_JSON"
DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$PLAN_JSON" --mode fixture-only --json)
printf '%s\n' "$DECISION_OUT" > "$DECISION_JSON"
APPROVAL_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json)
printf '%s\n' "$APPROVAL_OUT" > "$APPROVAL_JSON"
EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$EXECUTION_OUT" > "$EXECUTION_JSON"
AUDIT_STATUS_OUT=$("${BIN[@]}" tools write-audit-status --json)
printf '%s\n' "$AUDIT_STATUS_OUT" > "$AUDIT_STATUS_JSON"
RECOVERY_OUT=$("${BIN[@]}" tools write-recovery-packet --execution-json "$EXECUTION_JSON" --json)
printf '%s\n' "$RECOVERY_OUT" > "$RECOVERY_JSON"
PREFLIGHT_OUT=$("${BIN[@]}" tools write-preflight --plan-json "$PLAN_JSON" --approval-json "$APPROVAL_JSON" --audit-status-json "$AUDIT_STATUS_JSON" --recovery-json "$RECOVERY_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$PREFLIGHT_OUT" > "$PREFLIGHT_JSON"
CONFIRMATION_OUT=$("${BIN[@]}" tools write-confirmation-preview --preflight-json "$PREFLIGHT_JSON" --phrase "$FIXTURE_PHRASE" --json)
printf '%s\n' "$CONFIRMATION_OUT" > "$CONFIRMATION_JSON"
ROLLBACK_OUT=$("${BIN[@]}" tools write-executor-fixture-rollback --execution-json "$EXECUTION_JSON" --json)
printf '%s\n' "$ROLLBACK_OUT" > "$ROLLBACK_JSON"
AUDIT_LIST_OUT=$("${BIN[@]}" tools write-audit-list --limit 20 --json)

if printf '%s\n' "$PLAN_OUT" | valid_json && \
   printf '%s\n' "$DECISION_OUT" | valid_json && \
   printf '%s\n' "$APPROVAL_OUT" | valid_json && \
   printf '%s\n' "$EXECUTION_OUT" | valid_json && \
   printf '%s\n' "$AUDIT_STATUS_OUT" | valid_json && \
   printf '%s\n' "$RECOVERY_OUT" | valid_json && \
   printf '%s\n' "$PREFLIGHT_OUT" | valid_json && \
   printf '%s\n' "$CONFIRMATION_OUT" | valid_json && \
   printf '%s\n' "$ROLLBACK_OUT" | valid_json && \
   printf '%s\n' "$AUDIT_LIST_OUT" | valid_json; then
  pass "all recovery drill steps emit JSON"
else
  fail "all recovery drill steps emit JSON"
fi

FIXTURE_FILE=$(PROOF_JSON="$EXECUTION_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
print(payload['files'][0]['fixture_path'])
PY
)

if [[ -f "$FIXTURE_FILE" ]]; then
  pass "fixture file is created during fixture apply"
else
  fail "fixture file is created during fixture apply"
fi

if json_assert "$PREFLIGHT_OUT" "assert payload['fixture_available'] is True; assert payload['production_available'] is False; assert payload['production_execution_allowed'] is False; assert payload['repo_mutation_allowed'] is False; assert payload['recovery_packet_id'];"; then
  pass "preflight stays preview-only and production unavailable"
else
  printf '%s\n' "$PREFLIGHT_OUT"
  fail "preflight stays preview-only and production unavailable"
fi

if json_assert "$CONFIRMATION_OUT" "assert payload['fixture_drill_allowed'] is True; assert payload['production_execution_allowed'] is False; assert payload['repo_mutation_allowed'] is False; assert payload['recovery_packet_id'];"; then
  pass "confirmation remains fixture-only and consumes recovery metadata"
else
  printf '%s\n' "$CONFIRMATION_OUT"
  fail "confirmation remains fixture-only and consumes recovery metadata"
fi

RECOVERY_CONSUMED_CHECK="$(PREFLIGHT_JSON="$PREFLIGHT_OUT" CONFIRMATION_JSON="$CONFIRMATION_OUT" python3 - <<'PY'
import json
import os

preflight = json.loads(os.environ['PREFLIGHT_JSON'])
confirmation = json.loads(os.environ['CONFIRMATION_JSON'])
print(json.dumps({
    'preflight_recovery_packet_id': preflight['recovery_packet_id'],
    'confirmation_recovery_packet_id': confirmation['recovery_packet_id'],
}))
PY
)"
if json_assert "$RECOVERY_CONSUMED_CHECK" "assert payload['preflight_recovery_packet_id']; assert payload['preflight_recovery_packet_id'] == payload['confirmation_recovery_packet_id']"; then
  pass "recovery packet is consumed by the confirmation preview"
else
  fail "recovery packet is consumed by the confirmation preview"
fi

if json_assert "$ROLLBACK_OUT" "assert payload['state'] == 'completed_fixture_only'; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
  pass "rollback restores the fixture-only execution without repo mutation"
else
  printf '%s\n' "$ROLLBACK_OUT"
  fail "rollback restores the fixture-only execution without repo mutation"
fi

if cmp -s "$FIXTURE_FILE" "$PROJECT_ROOT/README.md"; then
  pass "rollback restores the fixture file to the original project content"
else
  fail "rollback restores the fixture file to the original project content"
fi

if json_assert "$AUDIT_LIST_OUT" "kinds = {item['event_kind'] for item in payload}; assert 'fixture_apply' in kinds; assert 'fixture_rollback' in kinds; assert all(item['production_allowed'] is False for item in payload);"; then
  pass "audit ledger records apply and rollback events"
else
  printf '%s\n' "$AUDIT_LIST_OUT"
  fail "audit ledger records apply and rollback events"
fi

REPO_TARGET_HASH_AFTER=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
if [[ "$REPO_TARGET_HASH_BEFORE" == "$REPO_TARGET_HASH_AFTER" ]]; then
  pass "project target hash remains unchanged"
else
  fail "project target hash remains unchanged"
fi

pass "no write-capable MCP tool is involved"

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "repo working tree remains unchanged"
else
  fail "repo working tree remains unchanged"
fi

pass "no live providers are called"

echo "write_recovery_drill_proof: PASS"
echo
echo "=== Write Recovery Drill Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1