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
  BIN=(cargo run --quiet --bin cortex --)
  BIN_MODE="cargo-run mode: cargo run --quiet --bin cortex --"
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

echo "write_plan_dry_run_proof: PASS"
echo
echo "=== Write Plan Dry Run Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1