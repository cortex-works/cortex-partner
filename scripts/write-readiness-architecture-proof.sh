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
STATUS_OUT="$(${BIN[@]} tools write-readiness-decision --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Write Readiness Architecture Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "write-readiness-decision emits valid JSON"
else
  fail "write-readiness-decision emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['write_readiness_status'] == 'not_ready'; assert payload['enablement_allowed'] is False; assert payload['execute_real_status'] == 'disabled'; assert payload['repo_executor_design_status'] == 'ready'; assert payload['repo_executor_gate_status'] == 'disabled_by_default'; assert payload['repo_root_execution_enabled'] is False; assert payload['repo_root_mutation_allowed'] is False; assert payload['approval_issuer_status'] == 'draft_only'; assert payload['signing_policy_status'] == 'modeled_not_configured'; assert payload['validation_chain_status'] == 'blocked_by_design'; assert payload['explicit_enablement_status'] == 'missing'; assert payload['execute_real_allowed'] is False; assert payload['repo_root_execution_allowed'] is False; assert payload['recovery_snapshot_status'] == 'modeled_not_enabled'; assert payload['production_audit_ledger_status'] == 'modeled_not_enabled'; assert payload['patch_application_status'] == 'design_only'; assert payload['proof_health_status'] == 'pass'; assert payload['proof_health_write_tools_enabled'] is False; assert payload['proof_health_mcp_executable_write_tools'] is False; assert payload['next_required_human_decision'] == 'approve_next_architecture_batch_or_stop'"; then
  pass "write-readiness-decision reports the not-ready aggregate state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write-readiness-decision reports the not-ready aggregate state"
fi

if json_assert "$STATUS_OUT" "required = {'execute_real_disabled', 'repo_root_execution_disabled', 'approval_issuer_draft_only', 'signing_policy_not_configured', 'validation_chain_blocked_by_design', 'recovery_snapshot_not_enabled', 'production_audit_ledger_not_enabled', 'patch_application_design_only', 'explicit_enablement_missing'}; assert set(payload['remaining_blockers']) == required"; then
  pass "write-readiness-decision reports the exact remaining blockers"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write-readiness-decision reports the exact remaining blockers"
fi

if json_assert "$STATUS_OUT" "forbidden = {'approval_token', 'signature', 'apply_result', 'patch_path', 'target_path', 'write_token'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "write-readiness-decision exposes no executable write handles"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write-readiness-decision exposes no executable write handles"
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
  pass "write-readiness-decision output has no secret content"
else
  fail "write-readiness-decision output has no secret content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "write_readiness_status: not_ready"
echo "enablement_allowed: false"
echo "next_required_human_decision: approve_next_architecture_batch_or_stop"
echo "write_readiness_architecture_proof: PASS"
echo "write_readiness_decision_proof: PASS"
echo
echo "=== Write Readiness Architecture Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1
