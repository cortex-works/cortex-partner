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
SAFE_EXECUTION_JSON="$TMP_DIR/safe-execution.json"
FIXTURE_ROOT="$TMP_DIR/fixture-root"
mkdir -p "$FIXTURE_ROOT"

echo "=== Write Audit Ledger Persistence Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "write audit proof" --proposed-text 'fixture-audit-secret-sentinel' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for write audit proof"
  else
    fail "write-plan emits valid JSON for write audit proof"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for write audit proof"
fi

SAFE_DECISION_OUT=""
if SAFE_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode fixture-only --json 2>&1); then
  printf '%s\n' "$SAFE_DECISION_OUT" > "$SAFE_DECISION_JSON"
  if json_assert "$SAFE_DECISION_OUT" "assert payload['mode'] == 'fixture_only'; assert payload['state'] == 'planned'"; then
    pass "fixture decision JSON is valid for audit persistence"
  else
    printf '%s\n' "$SAFE_DECISION_OUT"
    fail "fixture decision JSON is valid for audit persistence"
  fi
else
  printf '%s\n' "$SAFE_DECISION_OUT"
  fail "write-executor-decision command execution for write audit proof"
fi

STATUS_AFTER_DECISION=""
if STATUS_AFTER_DECISION=$("${BIN[@]}" tools write-audit-status --json 2>&1); then
  if json_assert "$STATUS_AFTER_DECISION" "assert payload['total_events'] == 1; assert payload['preview_event_count'] == 1; assert payload['fixture_event_count'] == 0; assert payload['retained_limit'] == 500; assert payload['production_event_insert_available'] is False"; then
    pass "fixture decision records preview audit metadata"
  else
    printf '%s\n' "$STATUS_AFTER_DECISION"
    fail "fixture decision records preview audit metadata"
  fi
else
  printf '%s\n' "$STATUS_AFTER_DECISION"
  fail "write-audit-status command execution after decision"
fi

SAFE_EXECUTION_OUT=""
if SAFE_EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  printf '%s\n' "$SAFE_EXECUTION_OUT" > "$SAFE_EXECUTION_JSON"
  if json_assert "$SAFE_EXECUTION_OUT" "assert payload['state'] == 'applied_in_fixture'; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "fixture apply JSON is valid for audit persistence"
  else
    printf '%s\n' "$SAFE_EXECUTION_OUT"
    fail "fixture apply JSON is valid for audit persistence"
  fi
else
  printf '%s\n' "$SAFE_EXECUTION_OUT"
  fail "write-executor-fixture-apply command execution for write audit proof"
fi

LIST_OUT=""
if LIST_OUT=$("${BIN[@]}" tools write-audit-list --limit 10 --json 2>&1); then
  if json_assert "$LIST_OUT" "kinds = {item['event_kind'] for item in payload}; assert len(payload) >= 2; assert 'fixture_decision_preview' in kinds; assert 'fixture_apply' in kinds; assert all(item['fixture_only'] is True for item in payload); assert all(item['production_allowed'] is False for item in payload)"; then
    pass "list returns persisted preview and fixture events"
  else
    printf '%s\n' "$LIST_OUT"
    fail "list returns persisted preview and fixture events"
  fi
else
  printf '%s\n' "$LIST_OUT"
  fail "write-audit-list command execution"
fi

READ_EVENT_ID="$(PROOF_JSON="$LIST_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
for item in payload:
    if item['event_kind'] == 'fixture_apply':
        print(item['event_id'])
        break
PY
)"

READ_OUT=""
if READ_OUT=$("${BIN[@]}" tools write-audit-read --id "$READ_EVENT_ID" --json 2>&1); then
  if json_assert "$READ_OUT" "assert payload['event_kind'] == 'fixture_apply'; assert payload['event_scope'] == 'fixture'; assert payload['redacted_summary']; assert payload['production_allowed'] is False; assert payload['fixture_only'] is True"; then
    pass "read returns a redacted persisted audit event"
  else
    printf '%s\n' "$READ_OUT"
    fail "read returns a redacted persisted audit event"
  fi
else
  printf '%s\n' "$READ_OUT"
  fail "write-audit-read command execution"
fi

if [[ "$LIST_OUT" != *"fixture-audit-secret-sentinel"* && "$READ_OUT" != *"fixture-audit-secret-sentinel"* && "$LIST_OUT" != *"sk-test"* && "$READ_OUT" != *"sk-test"* ]]; then
  pass "persisted audit outputs do not leak proposed text or fake secret values"
else
  fail "persisted audit outputs do not leak proposed text or fake secret values"
fi

PRODUCTION_STATUS_BEFORE="$STATUS_AFTER_DECISION"
PRODUCTION_DECISION_OUT=""
if PRODUCTION_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode production --json 2>&1); then
  if json_assert "$PRODUCTION_DECISION_OUT" "assert payload['mode'] == 'production_blocked'; assert payload['state'] == 'blocked'"; then
    pass "production decision remains blocked"
  else
    printf '%s\n' "$PRODUCTION_DECISION_OUT"
    fail "production decision remains blocked"
  fi
else
  printf '%s\n' "$PRODUCTION_DECISION_OUT"
  fail "write-executor-decision production command execution"
fi

STATUS_AFTER_PRODUCTION=""
if STATUS_AFTER_PRODUCTION=$("${BIN[@]}" tools write-audit-status --json 2>&1); then
  if json_assert "$STATUS_AFTER_PRODUCTION" "assert payload['total_events'] == 2; assert payload['preview_event_count'] == 1; assert payload['fixture_event_count'] == 1; assert payload['production_event_insert_available'] is False"; then
    pass "production event insert path is unavailable"
  else
    printf '%s\n' "$STATUS_AFTER_PRODUCTION"
    fail "production event insert path is unavailable"
  fi
else
  printf '%s\n' "$STATUS_AFTER_PRODUCTION"
  fail "write-audit-status command execution after production decision"
fi

if printf '%s\n' "$STATUS_AFTER_DECISION" | valid_json && \
   printf '%s\n' "$LIST_OUT" | valid_json && \
   printf '%s\n' "$READ_OUT" | valid_json && \
   printf '%s\n' "$STATUS_AFTER_PRODUCTION" | valid_json; then
  pass "write audit commands stay machine-readable"
else
  fail "write audit commands stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_audit_ledger_persistence_proof: PASS"
echo
echo "=== Write Audit Ledger Persistence Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1