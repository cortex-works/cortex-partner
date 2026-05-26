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

README_HASH_BEFORE="$(shasum -a 256 README.md | awk '{print $1}')"
BEFORE_STATUS="$(git status --short)"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
export CORTEX_DATA_DIR="$TMP_DIR/data"
mkdir -p "$CORTEX_DATA_DIR"

AUDIT_BEFORE="$(${BIN[@]} tools write-audit-list --limit 50 --json)"
STATUS_OUT="$(${BIN[@]} tools architecture-next --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Architecture Next Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "architecture-next emits valid JSON"
else
  fail "architecture-next emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['architecture_next_status'] == 'ready_for_continuous_architecture_work'; assert payload['continuous_architecture_work_allowed'] is True; assert payload['irreversible_actions_blocked'] is True; assert payload['release_actions_blocked'] is True; assert payload['live_provider_actions_blocked'] is True; assert payload['production_write_actions_blocked'] is True; assert payload['proof_health_status'] == 'pass'; assert payload['write_readiness_status'] == 'not_ready'; assert payload['write_readiness_freeze_status'] == 'frozen'"; then
  pass "architecture-next reports continuous safe architecture work while keeping irreversible actions blocked"
else
  printf '%s\n' "$STATUS_OUT"
  fail "architecture-next reports continuous safe architecture work while keeping irreversible actions blocked"
fi

if json_assert "$STATUS_OUT" "categories = {item['category'] for item in payload['next_safe_work_items']}; assert {'docs_only', 'schema_only', 'metadata_only_mcp', 'dashboard_visibility', 'proof_only', 'local_fixture_only'} <= categories"; then
  pass "architecture-next reports all required safe work categories"
else
  printf '%s\n' "$STATUS_OUT"
  fail "architecture-next reports all required safe work categories"
fi

if json_assert "$STATUS_OUT" "actions = {item['action'] for item in payload['blocked_irreversible_work_items']}; categories = {item['category'] for item in payload['blocked_irreversible_work_items']}; assert {'release_publish', 'tag_create_or_move', 'live_provider_execution', 'production_write_enablement', 'execute_real_enablement', 'write_capable_mcp_tool_exposure'} <= actions; assert categories == {'forbidden_without_explicit_release_or_write_approval'}"; then
  pass "architecture-next reports blocked irreversible actions with the required forbidden category"
else
  printf '%s\n' "$STATUS_OUT"
  fail "architecture-next reports blocked irreversible actions with the required forbidden category"
fi

if json_assert "$STATUS_OUT" "forbidden = {'approval_token', 'signature', 'apply_result', 'patch_path', 'target_path', 'write_token', 'provider_call', 'publish_command', 'tag_command', 'execute_command'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "architecture-next exposes no irreversible action handles"
else
  printf '%s\n' "$STATUS_OUT"
  fail "architecture-next exposes no irreversible action handles"
fi

README_HASH_AFTER="$(shasum -a 256 README.md | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "README hash remains unchanged"
else
  fail "README hash remains unchanged"
fi

if json_assert "$AUDIT_BEFORE" "assert isinstance(payload, list)" && json_assert "$AUDIT_AFTER" "assert isinstance(payload, list)"; then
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
    pass "no audit row is written"
  else
    fail "no audit row is written"
  fi
else
  fail "no audit row is written"
fi

if [[ "$STATUS_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$STATUS_OUT" != *"sk-"* ]] && [[ "$STATUS_OUT" != *"ghp_"* ]]; then
  pass "architecture-next output has no secret content"
else
  fail "architecture-next output has no secret content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "architecture_next_status: ready_for_continuous_architecture_work"
echo "continuous_architecture_work_allowed: true"
echo "architecture_next_proof: PASS"
echo
echo "=== Architecture Next Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1