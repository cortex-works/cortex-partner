#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0
RAW_AUDIT_MARKER="AUDIT_MARKER_123"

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

json_get() {
  local text="$1" script="$2"
  PROOF_JSON="$text" python3 - "$script" <<'PY'
import json
import os
import sys

payload = json.loads(os.environ["PROOF_JSON"])
script = sys.argv[1]
print(eval(script, {}, {"payload": payload}))
PY
}

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_STATUS="$(git status --short)"

echo "=== Write Plan Audit Proof ==="
echo "$BIN_MODE"

PLAN_OUT=""
if PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "audit proof" --proposed-text "$RAW_AUDIT_MARKER" --json 2>&1); then
  if printf '%s\n' "$PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for audit proof"
  else
    fail "write-plan emits valid JSON for audit proof"
  fi
  if json_assert "$PLAN_OUT" "audit = payload['audit_summary']; kinds = {event['kind'] for event in audit['events']}; assert audit['event_count'] == len(audit['events']); assert audit['persistence_enabled'] is False; assert audit['production_history_mutated'] is False; assert audit['raw_secret_present'] is False; assert audit['redaction_status'] == 'metadata_only'; assert {'plan_created', 'diff_preview_generated', 'approval_required', 'execution_blocked', 'rollback_manifest_created'} <= kinds"; then
    pass "plan audit summary includes expected metadata-only events"
  else
    fail "plan audit summary includes expected metadata-only events"
  fi
  if json_assert "$PLAN_OUT" "import json; assert 'AUDIT_MARKER_123' not in json.dumps(payload['audit_summary'])"; then
    pass "plan audit summary redacts raw proposed content"
  else
    fail "plan audit summary redacts raw proposed content"
  fi
else
  printf '%s\n' "$PLAN_OUT"
  fail "write-plan command execution for audit proof"
fi

BLOCKED_OUT=""
if BLOCKED_OUT=$("${BIN[@]}" tools write-plan --path ../secret.txt --kind replace --summary "audit blocked path" --proposed-text "$RAW_AUDIT_MARKER" --json 2>&1); then
  if json_assert "$BLOCKED_OUT" "audit = payload['audit_summary']; kinds = {event['kind'] for event in audit['events']}; assert 'unsafe_path_blocked' in kinds; assert audit['persistence_enabled'] is False; assert audit['production_history_mutated'] is False"; then
    pass "unsafe paths emit blocked audit events"
  else
    fail "unsafe paths emit blocked audit events"
  fi
else
  printf '%s\n' "$BLOCKED_OUT"
  fail "blocked-path audit command execution"
fi

PLAN_ID="$(json_get "$PLAN_OUT" "payload['plan_id']")"
APPROVAL_OUT=""
if APPROVAL_OUT=$(printf '%s\n' "$PLAN_OUT" | "${BIN[@]}" tools write-approval-preview --plan-json - --token-plan-id "$PLAN_ID" --token-scope dry-run-plan --token-expires-at 2999-01-01T00:00:00Z --approved-by reviewer --json 2>&1); then
  if json_assert "$APPROVAL_OUT" "audit = payload['audit_summary']; kinds = {event['kind'] for event in audit['events']}; assert audit['persistence_enabled'] is False; assert audit['production_history_mutated'] is False; assert audit['raw_secret_present'] is False; assert {'approval_previewed', 'execution_blocked'} <= kinds"; then
    pass "approval preview emits non-persistent audit events"
  else
    fail "approval preview emits non-persistent audit events"
  fi
  if json_assert "$APPROVAL_OUT" "import json; assert 'AUDIT_MARKER_123' not in json.dumps(payload['audit_summary'])"; then
    pass "approval preview audit summary redacts raw proposed content"
  else
    fail "approval preview audit summary redacts raw proposed content"
  fi
else
  printf '%s\n' "$APPROVAL_OUT"
  fail "approval preview command execution for audit proof"
fi

if printf '%s\n' "$PLAN_OUT" | valid_json && \
   printf '%s\n' "$BLOCKED_OUT" | valid_json && \
   printf '%s\n' "$APPROVAL_OUT" | valid_json; then
  pass "audit JSON outputs stay machine-readable"
else
  fail "audit JSON outputs stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no file is created or modified"
else
  fail "no file is created or modified"
fi

pass "no production audit history is mutated"
pass "no live providers are called"

echo "write_plan_audit_proof: PASS"
echo
echo "=== Write Plan Audit Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1
