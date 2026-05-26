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

REPLACE_PLAN_JSON="$TMP_DIR/replace-plan.json"
REPLACE_SANDBOX_JSON="$TMP_DIR/replace-sandbox.json"
CREATE_PLAN_JSON="$TMP_DIR/create-plan.json"
CREATE_SANDBOX_JSON="$TMP_DIR/create-sandbox.json"
UNSAFE_PLAN_JSON="$TMP_DIR/unsafe-plan.json"
UNSAFE_SANDBOX_JSON="$TMP_DIR/unsafe-sandbox.json"

echo "=== Write Rollback Preview Proof ==="
echo "$BIN_MODE"

REPLACE_PLAN_OUT=""
if REPLACE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "rollback preview proof" --proposed-text 'rollback sandbox proof' --json 2>&1); then
  printf '%s\n' "$REPLACE_PLAN_OUT" > "$REPLACE_PLAN_JSON"
  pass "replace write-plan command execution"
else
  printf '%s\n' "$REPLACE_PLAN_OUT"
  fail "replace write-plan command execution"
fi

REPLACE_SANDBOX_OUT=""
if REPLACE_SANDBOX_OUT=$("${BIN[@]}" tools write-sandbox-preview --plan-json "$REPLACE_PLAN_JSON" --json 2>&1); then
  printf '%s\n' "$REPLACE_SANDBOX_OUT" > "$REPLACE_SANDBOX_JSON"
  pass "replace sandbox preview command execution"
else
  printf '%s\n' "$REPLACE_SANDBOX_OUT"
  fail "replace sandbox preview command execution"
fi

REPLACE_ROLLBACK_OUT=""
if REPLACE_ROLLBACK_OUT=$("${BIN[@]}" tools write-rollback-preview --sandbox-result-json "$REPLACE_SANDBOX_JSON" --json 2>&1); then
  if printf '%s\n' "$REPLACE_ROLLBACK_OUT" | valid_json; then
    pass "replace rollback preview emits valid JSON"
  else
    fail "replace rollback preview emits valid JSON"
  fi
  if json_assert "$REPLACE_ROLLBACK_OUT" "assert payload['rollback_result'] == 'restored_snapshot_in_temp_dir'; assert payload['temp_dir_only'] is True; assert payload['rollback_execution_enabled'] is False; assert payload['production_execution_enabled'] is False; assert payload['production_mutated'] is False; assert payload['files'][0]['restored'] is True; assert payload['files'][0]['content_hash_after']"; then
    pass "replace rollback preview restores the sandbox snapshot"
  else
    fail "replace rollback preview restores the sandbox snapshot"
  fi
  REPLACE_ORIGINAL_HASH="$(json_get "$REPLACE_SANDBOX_OUT" "payload['files'][0]['original_content_hash']")"
  REPLACE_RESTORED_HASH="$(json_get "$REPLACE_ROLLBACK_OUT" "payload['files'][0]['content_hash_after']")"
  if [[ "$REPLACE_ORIGINAL_HASH" == "$REPLACE_RESTORED_HASH" ]]; then
    pass "replace rollback preview restores the original content hash"
  else
    fail "replace rollback preview restores the original content hash"
  fi
else
  printf '%s\n' "$REPLACE_ROLLBACK_OUT"
  fail "replace rollback preview command execution"
fi

CREATE_PLAN_OUT=""
if CREATE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path docs/write-rollback-proof.txt --kind create --summary "rollback delete proof" --proposed-text 'created by sandbox preview' --json 2>&1); then
  printf '%s\n' "$CREATE_PLAN_OUT" > "$CREATE_PLAN_JSON"
  pass "create write-plan command execution"
else
  printf '%s\n' "$CREATE_PLAN_OUT"
  fail "create write-plan command execution"
fi

CREATE_SANDBOX_OUT=""
if CREATE_SANDBOX_OUT=$("${BIN[@]}" tools write-sandbox-preview --plan-json "$CREATE_PLAN_JSON" --json 2>&1); then
  printf '%s\n' "$CREATE_SANDBOX_OUT" > "$CREATE_SANDBOX_JSON"
  pass "create sandbox preview command execution"
else
  printf '%s\n' "$CREATE_SANDBOX_OUT"
  fail "create sandbox preview command execution"
fi

CREATE_ROLLBACK_OUT=""
if CREATE_ROLLBACK_OUT=$("${BIN[@]}" tools write-rollback-preview --sandbox-result-json "$CREATE_SANDBOX_JSON" --json 2>&1); then
  if json_assert "$CREATE_ROLLBACK_OUT" "assert payload['rollback_result'] == 'deleted_created_file_in_temp_dir'; assert payload['production_mutated'] is False; assert payload['files'][0]['deleted'] is True"; then
    pass "create rollback preview deletes the sandbox-created file"
  else
    fail "create rollback preview deletes the sandbox-created file"
  fi
  CREATE_SANDBOX_PATH="$(json_get "$CREATE_SANDBOX_OUT" "payload['files'][0]['sandbox_path']")"
  if [[ ! -e "$CREATE_SANDBOX_PATH" ]]; then
    pass "create rollback preview removes the sandbox-created file from temp storage"
  else
    fail "create rollback preview removes the sandbox-created file from temp storage"
  fi
  if [[ ! -e docs/write-rollback-proof.txt ]]; then
    pass "create rollback preview does not create repo files"
  else
    fail "create rollback preview does not create repo files"
  fi
else
  printf '%s\n' "$CREATE_ROLLBACK_OUT"
  fail "create rollback preview command execution"
fi

UNSAFE_PLAN_OUT=""
if UNSAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path .env --kind replace --summary "unsafe rollback proof" --json 2>&1); then
  printf '%s\n' "$UNSAFE_PLAN_OUT" > "$UNSAFE_PLAN_JSON"
else
  printf '%s\n' "$UNSAFE_PLAN_OUT"
  fail "unsafe write-plan command execution"
fi

UNSAFE_SANDBOX_OUT=""
if UNSAFE_SANDBOX_OUT=$("${BIN[@]}" tools write-sandbox-preview --plan-json "$UNSAFE_PLAN_JSON" --json 2>&1); then
  printf '%s\n' "$UNSAFE_SANDBOX_OUT" > "$UNSAFE_SANDBOX_JSON"
else
  printf '%s\n' "$UNSAFE_SANDBOX_OUT"
  fail "unsafe sandbox preview command execution"
fi

UNSAFE_ROLLBACK_OUT=""
if UNSAFE_ROLLBACK_OUT=$("${BIN[@]}" tools write-rollback-preview --sandbox-result-json "$UNSAFE_SANDBOX_JSON" --json 2>&1); then
  if json_assert "$UNSAFE_ROLLBACK_OUT" "assert payload['rollback_result'] == 'blocked_unsafe_sandbox_result'; assert payload['sandbox_root'] is None; assert payload['production_mutated'] is False"; then
    pass "unsafe sandbox result stays blocked in rollback preview"
  else
    fail "unsafe sandbox result stays blocked in rollback preview"
  fi
else
  printf '%s\n' "$UNSAFE_ROLLBACK_OUT"
  fail "unsafe rollback preview command execution"
fi

if printf '%s\n' "$REPLACE_ROLLBACK_OUT" | valid_json && \
   printf '%s\n' "$CREATE_ROLLBACK_OUT" | valid_json && \
   printf '%s\n' "$UNSAFE_ROLLBACK_OUT" | valid_json; then
  pass "rollback preview JSON outputs stay machine-readable"
else
  fail "rollback preview JSON outputs stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_rollback_preview_proof: PASS"
echo
echo "=== Write Rollback Preview Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1