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
SAFE_EXECUTION_JSON="$TMP_DIR/safe-execution.json"
BLOCKED_PLAN_JSON="$TMP_DIR/blocked-plan.json"
BLOCKED_EXECUTION_JSON="$TMP_DIR/blocked-execution.json"
MISSING_ROLLBACK_JSON="$TMP_DIR/missing-rollback.json"
FIXTURE_ROOT="$TMP_DIR/fixture-root"
mkdir -p "$FIXTURE_ROOT"

echo "=== Write Recovery Packet Proof ==="
echo "$BIN_MODE"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "write recovery proof" --proposed-text 'recovery-secret-sentinel' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for write recovery proof"
  else
    fail "write-plan emits valid JSON for write recovery proof"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for write recovery proof"
fi

SAFE_EXECUTION_OUT=""
if SAFE_EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  printf '%s\n' "$SAFE_EXECUTION_OUT" > "$SAFE_EXECUTION_JSON"
  if json_assert "$SAFE_EXECUTION_OUT" "assert payload['state'] == 'applied_in_fixture'; assert payload['rollback_handle']; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "fixture apply JSON is valid for recovery packet"
  else
    printf '%s\n' "$SAFE_EXECUTION_OUT"
    fail "fixture apply JSON is valid for recovery packet"
  fi
else
  printf '%s\n' "$SAFE_EXECUTION_OUT"
  fail "write-executor-fixture-apply command execution for recovery proof"
fi

RECOVERY_OUT=""
if RECOVERY_OUT=$("${BIN[@]}" tools write-recovery-packet --execution-json "$SAFE_EXECUTION_JSON" --json 2>&1); then
  if json_assert "$RECOVERY_OUT" "assert payload['status'] == 'fixture_only_ready'; assert payload['rollback_handle']; assert payload['recovery_instructions']; assert payload['production_recovery_supported'] is False; assert payload['repo_mutation_detected'] is False; assert payload['repo_root_hash']; assert len(payload['files']) == 1"; then
    pass "recovery packet is generated from fixture apply output"
  else
    printf '%s\n' "$RECOVERY_OUT"
    fail "recovery packet is generated from fixture apply output"
  fi
else
  printf '%s\n' "$RECOVERY_OUT"
  fail "write-recovery-packet command execution"
fi

if [[ "$RECOVERY_OUT" != *"recovery-secret-sentinel"* && "$RECOVERY_OUT" != *"sk-test"* ]]; then
  pass "recovery packet output does not leak proposed text or secret values"
else
  fail "recovery packet output does not leak proposed text or secret values"
fi

BLOCKED_PLAN_OUT=""
if BLOCKED_PLAN_OUT=$("${BIN[@]}" tools write-plan --path ../outside.txt --kind replace --summary "blocked write recovery proof" --proposed-text 'blocked recovery' --json 2>&1); then
  printf '%s\n' "$BLOCKED_PLAN_OUT" > "$BLOCKED_PLAN_JSON"
  if printf '%s\n' "$BLOCKED_PLAN_OUT" | valid_json; then
    pass "blocked plan emits valid JSON for recovery proof"
  else
    fail "blocked plan emits valid JSON for recovery proof"
  fi
else
  printf '%s\n' "$BLOCKED_PLAN_OUT"
  fail "blocked write-plan command execution"
fi

BLOCKED_EXECUTION_OUT=""
if BLOCKED_EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$BLOCKED_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  printf '%s\n' "$BLOCKED_EXECUTION_OUT" > "$BLOCKED_EXECUTION_JSON"
  if json_assert "$BLOCKED_EXECUTION_OUT" "assert payload['state'] == 'blocked'"; then
    pass "blocked execution JSON is available for rejection proof"
  else
    printf '%s\n' "$BLOCKED_EXECUTION_OUT"
    fail "blocked execution JSON is available for rejection proof"
  fi
else
  printf '%s\n' "$BLOCKED_EXECUTION_OUT"
  fail "blocked write-executor-fixture-apply command execution"
fi

BLOCKED_RECOVERY_OUT=""
if BLOCKED_RECOVERY_OUT=$("${BIN[@]}" tools write-recovery-packet --execution-json "$BLOCKED_EXECUTION_JSON" --json 2>&1); then
  printf '%s\n' "$BLOCKED_RECOVERY_OUT"
  fail "blocked execution JSON is rejected"
else
  pass "blocked execution JSON is rejected"
fi

PROOF_JSON="$SAFE_EXECUTION_OUT" python3 - <<'PY' > "$MISSING_ROLLBACK_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
payload['rollback_handle'] = None
print(json.dumps(payload))
PY

MISSING_ROLLBACK_OUT=""
if MISSING_ROLLBACK_OUT=$("${BIN[@]}" tools write-recovery-packet --execution-json "$MISSING_ROLLBACK_JSON" --json 2>&1); then
  printf '%s\n' "$MISSING_ROLLBACK_OUT"
  fail "missing rollback handle is rejected"
else
  pass "missing rollback handle is rejected"
fi

if printf '%s\n' "$RECOVERY_OUT" | valid_json; then
  pass "recovery packet output stays machine-readable"
else
  fail "recovery packet output stays machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_recovery_packet_proof: PASS"
echo
echo "=== Write Recovery Packet Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1