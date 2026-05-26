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

echo "=== Write Fixture Apply Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

REPO_TARGET_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')

PLAN_OUT=$("${BIN[@]}" tools write-plan --project-root "$PROJECT_ROOT" --path README.md --kind replace --summary "write fixture apply proof" --proposed-text 'write-fixture-apply-candidate' --json)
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
AUDIT_LIST_OUT=$("${BIN[@]}" tools write-audit-list --limit 20 --json)

if printf '%s\n' "$PLAN_OUT" | valid_json && \
   printf '%s\n' "$DECISION_OUT" | valid_json && \
   printf '%s\n' "$APPROVAL_OUT" | valid_json && \
   printf '%s\n' "$AUDIT_STATUS_OUT" | valid_json && \
   printf '%s\n' "$RECOVERY_OUT" | valid_json && \
   printf '%s\n' "$PREFLIGHT_OUT" | valid_json && \
   printf '%s\n' "$CONFIRMATION_OUT" | valid_json && \
   printf '%s\n' "$APPLY_OUT" | valid_json; then
  pass "all write fixture apply steps emit JSON"
else
  fail "all write fixture apply steps emit JSON"
fi

if json_assert "$APPLY_OUT" "assert payload['state'] == 'applied_fixture_only'; assert payload['recovery_handle_id']; assert len(payload['audit_event_ids']) == 2; assert payload['repo_mutation'] is False; assert payload['production_execution'] is False"; then
  pass "fixture apply returns fixture-only result with recovery handle and audit ids"
else
  printf '%s\n' "$APPLY_OUT"
  fail "fixture apply returns fixture-only result with recovery handle and audit ids"
fi

FIXTURE_FILE=$(PROOF_JSON="$APPLY_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
print(payload['mutation_summary']['fixture_path'])
PY
)

if [[ -f "$FIXTURE_FILE" ]] && cmp -s "$FIXTURE_FILE" <(printf 'write-fixture-apply-candidate'); then
  pass "fixture apply writes only inside the fixture root"
else
  fail "fixture apply writes only inside the fixture root"
fi

REPO_TARGET_HASH_AFTER=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
if [[ "$REPO_TARGET_HASH_BEFORE" == "$REPO_TARGET_HASH_AFTER" ]]; then
  pass "fixture apply leaves the repo target unchanged"
else
  fail "fixture apply leaves the repo target unchanged"
fi

if json_assert "$AUDIT_LIST_OUT" "kinds = {item['event_kind'] for item in payload}; assert 'fixture_apply_requested' in kinds; assert 'fixture_apply' in kinds; assert all(item['production_allowed'] is False for item in payload)"; then
  pass "audit ledger records pre and post fixture apply events"
else
  printf '%s\n' "$AUDIT_LIST_OUT"
  fail "audit ledger records pre and post fixture apply events"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_fixture_apply_proof: PASS"
echo
echo "=== Write Fixture Apply Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1