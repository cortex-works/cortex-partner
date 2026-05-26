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
STATUS_OUT="$(${BIN[@]} tools write-readiness-freeze --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Write Readiness Freeze Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "write-readiness-freeze emits valid JSON"
else
  fail "write-readiness-freeze emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['write_readiness_status'] == 'not_ready'; assert payload['enablement_allowed'] is False; assert payload['execute_real_disabled'] is True; assert payload['repo_root_execution_disabled'] is True; assert payload['approval_issuer_draft_only'] is True; assert payload['signing_policy_not_configured'] is True; assert payload['validation_chain_blocked_by_design'] is True; assert payload['recovery_snapshot_not_enabled'] is True; assert payload['production_audit_ledger_not_enabled'] is True; assert payload['patch_application_design_only'] is True; assert payload['explicit_enablement_missing'] is True; assert payload['final_write_decision_required'] is True; assert payload['future_enablement_requires_new_approval'] is True; assert payload['proof_health_status'] == 'pass'; assert payload['proof_health_write_tools_enabled'] is False; assert payload['proof_health_mcp_executable_write_tools'] is False; assert payload['recommended_next_decision'] == 'stop_or_authorize_future_enablement_design'"; then
  pass "write-readiness-freeze reports the frozen not-ready state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write-readiness-freeze reports the frozen not-ready state"
fi

if json_assert "$STATUS_OUT" "required = {'execute_real_disabled', 'repo_root_execution_disabled', 'approval_issuer_draft_only', 'signing_policy_not_configured', 'validation_chain_blocked_by_design', 'recovery_snapshot_not_enabled', 'production_audit_ledger_not_enabled', 'patch_application_design_only', 'explicit_enablement_missing'}; assert set(payload['blockers']) == required"; then
  pass "write-readiness-freeze reports the exact blockers"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write-readiness-freeze reports the exact blockers"
fi

if json_assert "$STATUS_OUT" "assert len(payload['human_decision_options']) == 2; assert payload['human_decision_options'][0]['decision'] == 'stop'; assert payload['human_decision_options'][0]['requires_new_approval'] is False; assert payload['human_decision_options'][1]['decision'] == 'proceed_to_future_enablement_design'; assert payload['human_decision_options'][1]['requires_new_approval'] is True"; then
  pass "write-readiness-freeze reports both human decision options"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write-readiness-freeze reports both human decision options"
fi

if json_assert "$STATUS_OUT" "forbidden = {'approval_token', 'signature', 'apply_result', 'patch_path', 'target_path', 'write_token', 'provider_call', 'write_command'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "write-readiness-freeze exposes no write-capable handles"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write-readiness-freeze exposes no write-capable handles"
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
  pass "write-readiness-freeze output has no secret content"
else
  fail "write-readiness-freeze output has no secret content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "write_readiness_freeze_status: not_ready"
echo "enablement_allowed: false"
echo "recommended_next_decision: stop_or_authorize_future_enablement_design"
echo "write_readiness_freeze_proof: PASS"
echo
echo "=== Write Readiness Freeze Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1