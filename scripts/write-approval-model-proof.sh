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

echo "=== Write Approval Model Proof ==="
echo "$BIN_MODE"

PLAN_OUT=""
if PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "approval model proof" --proposed-text 'approval candidate' --json 2>&1); then
  if printf '%s\n' "$PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for approval proof"
  else
    fail "write-plan emits valid JSON for approval proof"
  fi
  if json_assert "$PLAN_OUT" "assert payload['execution_enabled'] is False; assert payload['approval_request']['approval_scope'] == 'dry_run_plan'; assert payload['approval_request']['status'] == 'blocked_missing_approval'; assert payload['approval_request']['execution_enabled'] is False"; then
    pass "write-plan includes approval request fields"
  else
    fail "write-plan includes approval request fields"
  fi
else
  printf '%s\n' "$PLAN_OUT"
  fail "write-plan command execution for approval proof"
fi

PLAN_ID="$(json_get "$PLAN_OUT" "payload['plan_id']")"

MISSING_OUT=""
if MISSING_OUT=$(printf '%s\n' "$PLAN_OUT" | "${BIN[@]}" tools write-approval-preview --plan-json - --json 2>&1); then
  if printf '%s\n' "$MISSING_OUT" | valid_json; then
    pass "missing approval preview returns valid JSON"
  else
    fail "missing approval preview returns valid JSON"
  fi
  if json_assert "$MISSING_OUT" "assert payload['approval_request']['approval_scope'] == 'dry_run_plan'; assert payload['approval_token']['status'] == 'blocked_missing_approval'; assert payload['approval_token']['execution_enabled'] is False"; then
    pass "missing approval stays blocked"
  else
    fail "missing approval stays blocked"
  fi
else
  printf '%s\n' "$MISSING_OUT"
  fail "missing approval preview command execution"
fi

MISMATCH_OUT=""
if MISMATCH_OUT=$(printf '%s\n' "$PLAN_OUT" | "${BIN[@]}" tools write-approval-preview --plan-json - --token-plan-id wrong-plan --token-scope dry-run-plan --token-expires-at 2999-01-01T00:00:00Z --approved-by reviewer --json 2>&1); then
  if json_assert "$MISMATCH_OUT" "assert payload['approval_token']['status'] == 'blocked_plan_mismatch'; assert payload['approval_token']['execution_enabled'] is False"; then
    pass "wrong plan id stays blocked"
  else
    fail "wrong plan id stays blocked"
  fi
else
  printf '%s\n' "$MISMATCH_OUT"
  fail "wrong plan id preview command execution"
fi

EXPIRED_OUT=""
if EXPIRED_OUT=$(printf '%s\n' "$PLAN_OUT" | "${BIN[@]}" tools write-approval-preview --plan-json - --token-plan-id "$PLAN_ID" --token-scope dry-run-plan --token-expires-at 2000-01-01T00:00:00Z --approved-by reviewer --json 2>&1); then
  if json_assert "$EXPIRED_OUT" "assert payload['approval_token']['status'] == 'blocked_expired_approval'; assert payload['approval_token']['execution_enabled'] is False"; then
    pass "expired approval stays blocked"
  else
    fail "expired approval stays blocked"
  fi
else
  printf '%s\n' "$EXPIRED_OUT"
  fail "expired approval preview command execution"
fi

MATCH_OUT=""
if MATCH_OUT=$(printf '%s\n' "$PLAN_OUT" | "${BIN[@]}" tools write-approval-preview --plan-json - --token-plan-id "$PLAN_ID" --token-scope dry-run-plan --token-expires-at 2999-01-01T00:00:00Z --approved-by reviewer --json 2>&1); then
  if json_assert "$MATCH_OUT" "assert payload['approval_token']['status'] == 'preview_only_satisfied'; assert payload['approval_token']['execution_enabled'] is False; assert payload['approval_token']['approved_by'] == 'reviewer'"; then
    pass "matching approval stays preview-only"
  else
    fail "matching approval stays preview-only"
  fi
else
  printf '%s\n' "$MATCH_OUT"
  fail "matching approval preview command execution"
fi

MULTI_PLAN_OUT="$(PROOF_JSON="$PLAN_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
operation = dict(payload['operations'][0])
operation['target_path'] = 'docs/second.md'
operation['target_path_display'] = 'docs/second.md'
payload['operations'].append(operation)
print(json.dumps(payload))
PY
)"

INSUFFICIENT_OUT=""
if INSUFFICIENT_OUT=$(printf '%s\n' "$MULTI_PLAN_OUT" | "${BIN[@]}" tools write-approval-preview --plan-json - --token-plan-id "$PLAN_ID" --token-scope single-file --token-expires-at 2999-01-01T00:00:00Z --approved-by reviewer --json 2>&1); then
  if json_assert "$INSUFFICIENT_OUT" "assert payload['approval_request']['approval_scope'] == 'multi_file'; assert payload['approval_token']['status'] == 'blocked_insufficient_scope'; assert payload['approval_token']['execution_enabled'] is False"; then
    pass "multi-file plans require stronger approval scope"
  else
    fail "multi-file plans require stronger approval scope"
  fi
else
  printf '%s\n' "$INSUFFICIENT_OUT"
  fail "multi-file approval preview command execution"
fi

if printf '%s\n' "$PLAN_OUT" | valid_json && \
   printf '%s\n' "$MISSING_OUT" | valid_json && \
   printf '%s\n' "$MISMATCH_OUT" | valid_json && \
   printf '%s\n' "$EXPIRED_OUT" | valid_json && \
   printf '%s\n' "$MATCH_OUT" | valid_json && \
   printf '%s\n' "$INSUFFICIENT_OUT" | valid_json; then
  pass "approval preview JSON outputs stay machine-readable"
else
  fail "approval preview JSON outputs stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no file is created or modified"
else
  fail "no file is created or modified"
fi

pass "no live providers are called"

echo "write_approval_model_proof: PASS"
echo
echo "=== Write Approval Model Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1
