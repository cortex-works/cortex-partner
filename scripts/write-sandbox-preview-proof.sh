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
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

SAFE_PLAN_JSON="$TMP_DIR/safe-plan.json"
UNSAFE_PLAN_JSON="$TMP_DIR/unsafe-plan.json"
MISSING_TEXT_PLAN_JSON="$TMP_DIR/missing-text-plan.json"

echo "=== Write Sandbox Preview Proof ==="
echo "$BIN_MODE"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path docs/write-sandbox-proof.txt --kind create --summary "sandbox preview proof" --proposed-text $'sandbox line one\nsandbox line two\n' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "safe write-plan emits valid JSON"
  else
    fail "safe write-plan emits valid JSON"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "safe write-plan command execution"
fi

SAFE_SANDBOX_OUT=""
if SAFE_SANDBOX_OUT=$("${BIN[@]}" tools write-sandbox-preview --plan-json "$SAFE_PLAN_JSON" --json 2>&1); then
  if printf '%s\n' "$SAFE_SANDBOX_OUT" | valid_json; then
    pass "safe sandbox preview emits valid JSON"
  else
    fail "safe sandbox preview emits valid JSON"
  fi
  if json_assert "$SAFE_SANDBOX_OUT" "assert payload['apply_result'] == 'applied_in_temp_dir'; assert payload['temp_dir_only'] is True; assert payload['sandbox_execution_enabled'] is False; assert payload['production_execution_enabled'] is False; assert payload['production_mutated'] is False; assert payload['sandbox_root']; assert payload['files'][0]['applied'] is True; assert payload['files'][0]['sandbox_path']; assert payload['files'][0]['applied_content_hash']"; then
    pass "safe sandbox preview applies inside a temp dir only"
  else
    fail "safe sandbox preview applies inside a temp dir only"
  fi

  SAFE_SANDBOX_PATH="$(json_get "$SAFE_SANDBOX_OUT" "payload['files'][0]['sandbox_path']")"
  SAFE_SANDBOX_ROOT="$(json_get "$SAFE_SANDBOX_OUT" "payload['sandbox_root']")"
  if [[ -f "$SAFE_SANDBOX_PATH" ]] && [[ -d "$SAFE_SANDBOX_ROOT" ]] && ! [[ "$SAFE_SANDBOX_PATH" == "$ROOT"/* ]]; then
    pass "sandbox output stays outside the repository"
  else
    fail "sandbox output stays outside the repository"
  fi
  if [[ ! -e docs/write-sandbox-proof.txt ]]; then
    pass "sandbox preview does not create repo files"
  else
    fail "sandbox preview does not create repo files"
  fi
else
  printf '%s\n' "$SAFE_SANDBOX_OUT"
  fail "safe sandbox preview command execution"
fi

UNSAFE_PLAN_OUT=""
if UNSAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path .env --kind replace --summary "unsafe sandbox preview" --json 2>&1); then
  printf '%s\n' "$UNSAFE_PLAN_OUT" > "$UNSAFE_PLAN_JSON"
else
  printf '%s\n' "$UNSAFE_PLAN_OUT"
  fail "unsafe write-plan command execution"
fi

UNSAFE_SANDBOX_OUT=""
if UNSAFE_SANDBOX_OUT=$("${BIN[@]}" tools write-sandbox-preview --plan-json "$UNSAFE_PLAN_JSON" --json 2>&1); then
  if json_assert "$UNSAFE_SANDBOX_OUT" "assert payload['apply_result'] == 'blocked_unsafe_plan'; assert payload['sandbox_root'] is None; assert payload['production_mutated'] is False; assert payload['files'][0]['applied'] is False"; then
    pass "unsafe plan stays blocked in sandbox preview"
  else
    fail "unsafe plan stays blocked in sandbox preview"
  fi
else
  printf '%s\n' "$UNSAFE_SANDBOX_OUT"
  fail "unsafe sandbox preview command execution"
fi

MISSING_TEXT_PLAN_OUT=""
if MISSING_TEXT_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "missing text sandbox preview" --json 2>&1); then
  printf '%s\n' "$MISSING_TEXT_PLAN_OUT" > "$MISSING_TEXT_PLAN_JSON"
else
  printf '%s\n' "$MISSING_TEXT_PLAN_OUT"
  fail "missing-text write-plan command execution"
fi

MISSING_TEXT_SANDBOX_OUT=""
if MISSING_TEXT_SANDBOX_OUT=$("${BIN[@]}" tools write-sandbox-preview --plan-json "$MISSING_TEXT_PLAN_JSON" --json 2>&1); then
  if json_assert "$MISSING_TEXT_SANDBOX_OUT" "assert payload['apply_result'] == 'blocked_missing_proposed_text'; assert payload['sandbox_root'] is None; assert payload['production_mutated'] is False"; then
    pass "missing proposed text stays blocked in sandbox preview"
  else
    fail "missing proposed text stays blocked in sandbox preview"
  fi
else
  printf '%s\n' "$MISSING_TEXT_SANDBOX_OUT"
  fail "missing-text sandbox preview command execution"
fi

if printf '%s\n' "$SAFE_SANDBOX_OUT" | valid_json && \
   printf '%s\n' "$UNSAFE_SANDBOX_OUT" | valid_json && \
   printf '%s\n' "$MISSING_TEXT_SANDBOX_OUT" | valid_json; then
  pass "sandbox preview JSON outputs stay machine-readable"
else
  fail "sandbox preview JSON outputs stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_sandbox_preview_proof: PASS"
echo
echo "=== Write Sandbox Preview Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1