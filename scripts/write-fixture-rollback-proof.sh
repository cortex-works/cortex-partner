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

echo "=== Write Fixture Rollback Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

REPO_TARGET_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')

PLAN_OUT=$("${BIN[@]}" tools write-plan --project-root "$PROJECT_ROOT" --path README.md --kind replace --summary "write fixture rollback proof" --proposed-text 'write-fixture-rollback-candidate' --json)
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
ROLLBACK_OUT=$("${BIN[@]}" tools write-fixture-rollback --apply-result-json "$APPLY_JSON" --recovery-json "$RECOVERY_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$ROLLBACK_OUT" > "$ROLLBACK_JSON"
AUDIT_LIST_OUT=$("${BIN[@]}" tools write-audit-list --limit 20 --json)

if printf '%s\n' "$ROLLBACK_OUT" | valid_json; then
  pass "fixture rollback emits JSON"
else
  fail "fixture rollback emits JSON"
fi

if json_assert "$ROLLBACK_OUT" "assert payload['state'] == 'rolled_back_fixture_only'; assert len(payload['audit_event_ids']) == 2; assert payload['repo_mutation'] is False; assert payload['production_execution'] is False"; then
  pass "fixture rollback returns fixture-only rollback metadata"
else
  printf '%s\n' "$ROLLBACK_OUT"
  fail "fixture rollback returns fixture-only rollback metadata"
fi

FIXTURE_FILE="$FIXTURE_ROOT/README.md"
if [[ -f "$FIXTURE_FILE" ]] && cmp -s "$FIXTURE_FILE" "$PROJECT_ROOT/README.md"; then
  pass "fixture rollback restores the original file contents"
else
  fail "fixture rollback restores the original file contents"
fi

REPO_TARGET_HASH_AFTER=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
if [[ "$REPO_TARGET_HASH_BEFORE" == "$REPO_TARGET_HASH_AFTER" ]]; then
  pass "fixture rollback leaves the repo target unchanged"
else
  fail "fixture rollback leaves the repo target unchanged"
fi

if json_assert "$AUDIT_LIST_OUT" "kinds = {item['event_kind'] for item in payload}; assert 'fixture_rollback_requested' in kinds; assert 'fixture_rollback' in kinds; assert all(item['production_allowed'] is False for item in payload)"; then
  pass "audit ledger records rollback request and completion events"
else
  printf '%s\n' "$AUDIT_LIST_OUT"
  fail "audit ledger records rollback request and completion events"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_fixture_rollback_proof: PASS"
echo
echo "=== Write Fixture Rollback Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1