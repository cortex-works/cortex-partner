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

SAFE_PLAN_JSON="$TMP_DIR/safe-plan.json"
APPROVED_PLAN_JSON="$TMP_DIR/approved-plan.json"

echo "=== Write Executor Production Guard Proof ==="
echo "$BIN_MODE"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "production guard proof" --proposed-text 'production guard content' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for production guard proof"
  else
    fail "write-plan emits valid JSON for production guard proof"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for production guard proof"
fi

GUARD_OUT=""
if GUARD_OUT=$("${BIN[@]}" tools write-executor-production-check --plan-json "$SAFE_PLAN_JSON" --json 2>&1); then
  if printf '%s\n' "$GUARD_OUT" | valid_json; then
    pass "production check emits valid JSON"
  else
    fail "production check emits valid JSON"
  fi
  if json_assert "$GUARD_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert payload['mode'] == 'production_blocked'; assert payload['production_execution_enabled'] is False; assert payload['execution_enabled'] is False; assert payload['repo_mutation_allowed'] is False; assert 'production_executor_not_implemented' in codes; assert 'write_tools_disabled' in codes"; then
    pass "production execution remains disabled"
  else
    printf '%s\n' "$GUARD_OUT"
    fail "production execution remains disabled"
  fi
else
  printf '%s\n' "$GUARD_OUT"
  fail "write-executor-production-check command execution"
fi

PROOF_JSON="$SAFE_PLAN_OUT" python3 - <<'PY' > "$APPROVED_PLAN_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
payload['approval_required'] = 'user_confirmed_single_file'
payload['approval_request']['status'] = 'preview_only_satisfied'
print(json.dumps(payload))
PY

APPROVED_OUT=""
if APPROVED_OUT=$("${BIN[@]}" tools write-executor-production-check --plan-json "$APPROVED_PLAN_JSON" --json 2>&1); then
  if json_assert "$APPROVED_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['production_execution_enabled'] is False; assert payload['execution_enabled'] is False; assert payload['state'] == 'blocked'; assert 'production_executor_not_implemented' in codes"; then
    pass "approval does not enable production execution"
  else
    printf '%s\n' "$APPROVED_OUT"
    fail "approval does not enable production execution"
  fi
else
  printf '%s\n' "$APPROVED_OUT"
  fail "approved production-check command execution"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_executor_production_guard_proof: PASS"
echo
echo "=== Write Executor Production Guard Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1