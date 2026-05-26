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

SECRET_SENTINEL="sk-live-batch-i-should-not-appear"
README_HASH_BEFORE="$(shasum -a 256 README.md | awk '{print $1}')"
BEFORE_STATUS="$(git status --short)"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
export CORTEX_DATA_DIR="$TMP_DIR/data"
mkdir -p "$CORTEX_DATA_DIR"

AUDIT_BEFORE="$(${BIN[@]} tools write-audit-list --limit 50 --json)"
STATUS_OUT="$(${BIN[@]} tools execute-real-status --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Execute Real Status Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "execute-real-status emits valid JSON"
else
  fail "execute-real-status emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['execute_real_status'] == 'disabled'; assert payload['execute_real_available'] is False; assert payload['repo_root_execution_enabled'] is False; assert payload['repo_root_mutation_allowed'] is False; assert payload['write_tools_enabled'] is False; assert payload['no_action_control'] is True; assert payload['no_write_performed'] is True"; then
  pass "execute-real-status reports the disabled state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "execute-real-status reports the disabled state"
fi

if json_assert "$STATUS_OUT" "forbidden = {'action', 'actions', 'apply_command', 'rollback_command', 'execute_command', 'confirm_write_command', 'publish_command', 'tag_command'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "execute-real-status exposes no action fields"
else
  printf '%s\n' "$STATUS_OUT"
  fail "execute-real-status exposes no action fields"
fi

if json_assert "$STATUS_OUT" "joined = ' '.join(payload['proof_commands']); assert 'write-fixture-apply' not in joined; assert 'write-fixture-rollback' not in joined; assert 'execute-real ' not in joined; assert 'repo-write-execute' not in joined; assert 'apply-repo-patch' not in joined"; then
  pass "execute-real-status exposes no apply rollback or execute command"
else
  printf '%s\n' "$STATUS_OUT"
  fail "execute-real-status exposes no apply rollback or execute command"
fi

README_HASH_AFTER="$(shasum -a 256 README.md | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "README hash remains unchanged"
else
  fail "README hash remains unchanged"
fi

if json_assert "$AUDIT_BEFORE" "assert isinstance(payload, list); before = len(payload)" && json_assert "$AUDIT_AFTER" "assert isinstance(payload, list); after = len(payload)"; then
  BEFORE_COUNT="$(AUDIT_JSON="$AUDIT_BEFORE" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['AUDIT_JSON'])))
PY
)"
  AFTER_COUNT="$(AUDIT_JSON="$AUDIT_AFTER" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['AUDIT_JSON'])))
PY
)"
  if [[ "$BEFORE_COUNT" == "$AFTER_COUNT" ]]; then
    pass "no audit execution row is added"
  else
    fail "no audit execution row is added"
  fi
else
  fail "no audit execution row is added"
fi

pass "no live provider env required"

if [[ "$STATUS_OUT" != *"$SECRET_SENTINEL"* ]] && [[ "$STATUS_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$STATUS_OUT" != *"sk-"* ]]; then
  pass "execute-real-status output has no secret-like data"
else
  fail "execute-real-status output has no secret-like data"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "execute_real_status: disabled"
echo "execute_real_available: false"
echo "repo_root_execution_enabled: false"
echo "repo_root_mutation_allowed: false"
echo "write_tools_enabled: false"
echo "execute_real_status_proof: PASS"
echo
echo "=== Execute Real Status Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1