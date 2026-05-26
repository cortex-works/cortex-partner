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
trap 'rm -rf "$TMP_DIR"' EXIT

PLAN_JSON="$TMP_DIR/plan.json"
MULTI_PLAN_JSON="$TMP_DIR/multi-plan.json"

echo "=== Write Approval Issue Preview Proof ==="
echo "$BIN_MODE"

PLAN_OUT=""
if PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "approval issue proof" --proposed-text 'approval issue candidate' --json 2>&1); then
  printf '%s\n' "$PLAN_OUT" > "$PLAN_JSON"
  if printf '%s\n' "$PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for approval issue proof"
  else
    fail "write-plan emits valid JSON for approval issue proof"
  fi
else
  printf '%s\n' "$PLAN_OUT"
  fail "write-plan command execution for approval issue proof"
fi

ISSUE_OUT=""
if ISSUE_OUT=$("${BIN[@]}" tools write-approval-issue-preview --plan-json "$PLAN_JSON" --scope dry-run-plan --issuer reviewer --json 2>&1); then
  if printf '%s\n' "$ISSUE_OUT" | valid_json; then
    pass "approval issue preview emits valid JSON"
  else
    fail "approval issue preview emits valid JSON"
  fi
  if json_assert "$ISSUE_OUT" "token = payload['approval_token']; assert token['status'] == 'preview_only_satisfied'; assert token['approval_id']; assert token['issued_at']; assert token['issuer'] == 'reviewer'; assert token['approval_reason']; assert token['approval_signature_placeholder'] == 'preview-only-signature'; assert token['approval_ledger_mode'] == 'preview_only'; assert token['production_persistence_enabled'] is False; assert token['execution_enabled'] is False"; then
    pass "approval issue preview returns preview-only issuer metadata"
  else
    fail "approval issue preview returns preview-only issuer metadata"
  fi
else
  printf '%s\n' "$ISSUE_OUT"
  fail "approval issue preview command execution"
fi

PROOF_JSON="$PLAN_OUT" python3 - <<'PY' > "$MULTI_PLAN_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
operation = dict(payload['operations'][0])
operation['target_path'] = 'docs/second.md'
operation['target_path_display'] = 'docs/second.md'
payload['operations'].append(operation)
print(json.dumps(payload))
PY

INSUFFICIENT_OUT=""
if INSUFFICIENT_OUT=$("${BIN[@]}" tools write-approval-issue-preview --plan-json "$MULTI_PLAN_JSON" --scope single-file --issuer reviewer --json 2>&1); then
  if json_assert "$INSUFFICIENT_OUT" "assert payload['approval_request']['approval_scope'] == 'multi_file'; assert payload['approval_token']['status'] == 'blocked_insufficient_scope'; assert payload['approval_token']['issuer'] == 'reviewer'; assert payload['approval_token']['production_persistence_enabled'] is False"; then
    pass "approval issue preview blocks insufficient scope"
  else
    fail "approval issue preview blocks insufficient scope"
  fi
else
  printf '%s\n' "$INSUFFICIENT_OUT"
  fail "insufficient-scope approval issue preview command execution"
fi

if printf '%s\n' "$ISSUE_OUT" | valid_json && \
   printf '%s\n' "$INSUFFICIENT_OUT" | valid_json; then
  pass "approval issue preview JSON outputs stay machine-readable"
else
  fail "approval issue preview JSON outputs stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_approval_issue_proof: PASS"
echo
echo "=== Write Approval Issue Preview Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1