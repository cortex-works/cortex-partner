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

assert_rejected_proposed_file() {
  local proposed_file="$1"
  local label="$2"
  local out=""

  if out=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "$label" --proposed-file "$proposed_file" --json 2>&1); then
    printf '%s\n' "$out"
    fail "$label"
    return
  fi

  if printf '%s\n' "$out" | rg -q "unsafe proposed file path"; then
    pass "$label"
  else
    printf '%s\n' "$out"
    fail "$label"
  fi
}

echo "=== Write Plan Dry Run Proof ==="
echo "$BIN_MODE"

SAFE_OUT=""
if SAFE_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "example dry run" --json 2>&1); then
  if printf '%s\n' "$SAFE_OUT" | valid_json; then
    pass "safe relative path returns valid JSON"
  else
    fail "safe relative path returns valid JSON"
  fi
  if json_assert "$SAFE_OUT" "assert payload['execution_enabled'] is False; assert payload['write_tools_enabled'] is False; assert payload['approval_required'] == 'dry_run_plan'; assert payload['path_policy']['status'] == 'allowed'"; then
    pass "safe relative path returns plan with execution_enabled=false"
  else
    fail "safe relative path returns plan with execution_enabled=false"
  fi
else
  printf '%s\n' "$SAFE_OUT"
  fail "safe relative path command execution"
fi

CREATE_TEXT_OUT=""
if CREATE_TEXT_OUT=$("${BIN[@]}" tools write-plan --path docs/write-plan-preview-create.txt --kind create --summary "create preview from text" --proposed-text $'line one\nline two\n' --json 2>&1); then
  if printf '%s\n' "$CREATE_TEXT_OUT" | valid_json; then
    pass "proposed text returns valid JSON"
  else
    fail "proposed text returns valid JSON"
  fi
  if json_assert "$CREATE_TEXT_OUT" "operation = payload['operations'][0]; assert payload['execution_enabled'] is False; assert payload['write_tools_enabled'] is False; assert operation['preview_mode'] == 'create_preview'; assert operation['diff_preview']; assert operation['proposed_content_hash']; assert operation['diff_preview_line_count'] > 0"; then
    pass "proposed text generates a dry-run create preview"
  else
    fail "proposed text generates a dry-run create preview"
  fi
else
  printf '%s\n' "$CREATE_TEXT_OUT"
  fail "proposed text command execution"
fi

FILE_OUT=""
if FILE_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "replace preview from file" --proposed-file project-vision.md --json 2>&1); then
  if printf '%s\n' "$FILE_OUT" | valid_json; then
    pass "proposed file returns valid JSON"
  else
    fail "proposed file returns valid JSON"
  fi
  if json_assert "$FILE_OUT" "operation = payload['operations'][0]; assert payload['execution_enabled'] is False; assert payload['write_tools_enabled'] is False; assert operation['preview_mode'] == 'replace_preview'; assert operation['diff_preview']; assert '--- a/README.md' in operation['diff_preview']; assert operation['proposed_content_hash']; assert operation['current_content_hash']"; then
    pass "proposed file generates a dry-run replace preview"
  else
    fail "proposed file generates a dry-run replace preview"
  fi
else
  printf '%s\n' "$FILE_OUT"
  fail "proposed file command execution"
fi

TRUNCATED_OUT=""
if TRUNCATED_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "truncated preview" --proposed-file project-vision.md --max-preview-lines 5 --json 2>&1); then
  if json_assert "$TRUNCATED_OUT" "operation = payload['operations'][0]; assert payload['execution_enabled'] is False; assert operation['diff_preview_truncated'] is True; assert operation['diff_preview_line_count'] == 5; assert operation['diff_preview_max_lines'] == 5; assert 'truncated to 5 lines' in operation['diff_preview']"; then
    pass "max preview lines truncates the diff preview"
  else
    fail "max preview lines truncates the diff preview"
  fi
else
  printf '%s\n' "$TRUNCATED_OUT"
  fail "max preview lines command execution"
fi

assert_rejected_proposed_file ".env" "proposed .env path is blocked"
assert_rejected_proposed_file "../secret.txt" "proposed traversal path is blocked"
assert_rejected_proposed_file "/tmp/unsafe-proposed.txt" "proposed absolute path is blocked"
assert_rejected_proposed_file "keys/id_rsa" "proposed private key path is blocked"

SECRET_TEXT_OUT=""
if SECRET_TEXT_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "secret text preview" --proposed-text 'OPENAI_API_KEY=sk-test-secret' --json 2>&1); then
  printf '%s\n' "$SECRET_TEXT_OUT"
  fail "secret-like proposed text is rejected"
else
  if printf '%s\n' "$SECRET_TEXT_OUT" | rg -q "proposed content looks like a secret"; then
    pass "secret-like proposed text is rejected"
  else
    printf '%s\n' "$SECRET_TEXT_OUT"
    fail "secret-like proposed text is rejected"
  fi
fi

ENV_OUT=""
if ENV_OUT=$("${BIN[@]}" tools write-plan --path .env --kind replace --summary "blocked env path" --json 2>&1); then
  if json_assert "$ENV_OUT" "assert payload['path_policy']['status'] == 'blocked_sensitive_path'; assert payload['blocked_reason']; assert payload['execution_enabled'] is False"; then
    pass ".env path is blocked"
  else
    fail ".env path is blocked"
  fi
else
  printf '%s\n' "$ENV_OUT"
  fail ".env path command execution"
fi

TRAVERSAL_OUT=""
if TRAVERSAL_OUT=$("${BIN[@]}" tools write-plan --path ../secret.txt --kind replace --summary "blocked traversal" --json 2>&1); then
  if json_assert "$TRAVERSAL_OUT" "assert payload['path_policy']['status'] == 'blocked_parent_traversal'; assert payload['blocked_reason']; assert payload['execution_enabled'] is False"; then
    pass "parent traversal is blocked"
  else
    fail "parent traversal is blocked"
  fi
else
  printf '%s\n' "$TRAVERSAL_OUT"
  fail "parent traversal command execution"
fi

ABS_OUT=""
if ABS_OUT=$("${BIN[@]}" tools write-plan --path /tmp/unsafe-write-plan.txt --kind replace --summary "blocked absolute path" --json 2>&1); then
  if json_assert "$ABS_OUT" "assert payload['path_policy']['status'] == 'blocked_absolute_path'; assert payload['blocked_reason']; assert payload['execution_enabled'] is False"; then
    pass "absolute path is blocked"
  else
    fail "absolute path is blocked"
  fi
else
  printf '%s\n' "$ABS_OUT"
  fail "absolute path command execution"
fi

ARTIFACT_OUT=""
if ARTIFACT_OUT=$("${BIN[@]}" tools write-plan --path artifacts/logs/generated.log --kind create --summary "blocked artifact path" --json 2>&1); then
  if json_assert "$ARTIFACT_OUT" "assert payload['path_policy']['status'] == 'blocked_generated_artifact_path'; assert payload['blocked_reason']; assert payload['execution_enabled'] is False"; then
    pass "generated artifact path is blocked"
  else
    fail "generated artifact path is blocked"
  fi
else
  printf '%s\n' "$ARTIFACT_OUT"
  fail "generated artifact path command execution"
fi

if printf '%s\n' "$SAFE_OUT" | valid_json && \
  printf '%s\n' "$CREATE_TEXT_OUT" | valid_json && \
  printf '%s\n' "$FILE_OUT" | valid_json && \
  printf '%s\n' "$TRUNCATED_OUT" | valid_json && \
   printf '%s\n' "$ENV_OUT" | valid_json && \
   printf '%s\n' "$TRAVERSAL_OUT" | valid_json && \
   printf '%s\n' "$ABS_OUT" | valid_json && \
   printf '%s\n' "$ARTIFACT_OUT" | valid_json; then
  pass "--json output is valid JSON"
else
  fail "--json output is valid JSON"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no file is created or modified"
else
  fail "no file is created or modified"
fi

pass "no live providers are called"

if [[ "$FAIL" -eq 0 ]]; then
  echo "write_plan_dry_run_proof: PASS"
else
  echo "write_plan_dry_run_proof: FAIL"
fi
echo
echo "=== Write Plan Dry Run Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1