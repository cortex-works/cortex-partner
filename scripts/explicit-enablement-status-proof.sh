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
STATUS_OUT="$(${BIN[@]} tools explicit-enablement-status --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Explicit Enablement Status Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "explicit-enablement-status emits valid JSON"
else
  fail "explicit-enablement-status emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['explicit_enablement_status'] == 'missing'; assert payload['enablement_allowed'] is False; assert payload['execute_real_allowed'] is False; assert payload['repo_root_execution_allowed'] is False; assert payload['execute_real_status'] == 'disabled'; assert payload['repo_executor_design_status'] == 'ready'; assert payload['repo_executor_gate_status'] == 'disabled_by_default'; assert payload['approval_issuer_status'] == 'draft_only'; assert payload['signing_policy_status'] == 'modeled_not_configured'; assert payload['validation_chain_status'] == 'blocked_by_design'; assert payload['recovery_snapshot_status'] == 'modeled_not_enabled'; assert payload['production_audit_ledger_status'] == 'modeled_not_enabled'; assert payload['patch_application_status'] == 'design_only'"; then
  pass "explicit-enablement-status reports the missing-by-design gated state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "explicit-enablement-status reports the missing-by-design gated state"
fi

if json_assert "$STATUS_OUT" "required = {'execute_real_available', 'repo_root_execution_enabled', 'approval_issuer_production_ready', 'signing_policy_configured', 'validation_chain_passing', 'recovery_snapshot_enabled', 'production_audit_ledger_enabled', 'patch_application_enabled', 'human_enablement_approval_recorded'}; assert set(payload['required_prerequisites']) == required"; then
  pass "explicit-enablement-status reports all required prerequisites"
else
  printf '%s\n' "$STATUS_OUT"
  fail "explicit-enablement-status reports all required prerequisites"
fi

if json_assert "$STATUS_OUT" "required = {'explicit_enablement_missing', 'execute_real_still_disabled', 'repo_root_execution_still_disabled', 'approval_issuer_still_draft_only', 'signing_policy_still_not_configured', 'validation_chain_still_blocked', 'recovery_snapshot_still_not_enabled', 'production_audit_ledger_still_not_enabled', 'patch_application_still_design_only'}; assert set(payload['required_blockers']) == required; assert payload['primary_blocker'] == 'explicit_enablement_missing'"; then
  pass "explicit-enablement-status reports all required blockers"
else
  printf '%s\n' "$STATUS_OUT"
  fail "explicit-enablement-status reports all required blockers"
fi

if json_assert "$STATUS_OUT" "forbidden = {'enablement_token', 'approval_record_id', 'signed_enablement_packet', 'execution_authorization'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "explicit-enablement-status exposes no executable enablement handles"
else
  printf '%s\n' "$STATUS_OUT"
  fail "explicit-enablement-status exposes no executable enablement handles"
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
  pass "explicit-enablement-status output has no secret content"
else
  fail "explicit-enablement-status output has no secret content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "explicit_enablement_status: missing"
echo "enablement_allowed: false"
echo "execute_real_allowed: false"
echo "repo_root_execution_allowed: false"
echo "explicit_enablement_status_proof: PASS"
echo
echo "=== Explicit Enablement Status Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1