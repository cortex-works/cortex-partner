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

STATUS_OUT="$(${BIN[@]} tools validation-chain-status --json)"

echo "=== Validation Chain Status Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "validation-chain-status emits valid JSON"
else
  fail "validation-chain-status emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['validation_chain_status'] == 'blocked_by_design'; assert payload['validation_passed'] is False; assert payload['repo_mutation_detected'] is False; assert payload['no_write_performed'] is True; checks = set(payload['required_checks']); blockers = set(payload['required_blockers']); assert checks == {'clean_worktree', 'target_path_policy', 'tracked_file_policy', 'secret_scan', 'binary_file_block', 'symlink_block', 'patch_size_limit', 'line_count_limit', 'approval_token_present', 'signing_policy_configured', 'recovery_snapshot_available', 'production_audit_ledger_available', 'dry_run_plan_matches_patch'}; assert blockers == {'validation_execution_blocked_by_design', 'approval_token_missing', 'signing_policy_not_configured', 'recovery_snapshot_not_available', 'production_audit_ledger_not_available', 'dry_run_plan_patch_binding_unavailable'}"; then
  pass "validation-chain-status reports the blocked-by-design validation architecture state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "validation-chain-status reports the blocked-by-design validation architecture state"
fi

README_HASH_AFTER="$(shasum -a 256 README.md | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "README hash remains unchanged"
else
  fail "README hash remains unchanged"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "validation_chain_status: blocked_by_design"
echo "validation_passed: false"
echo "validation_chain_status_proof: PASS"
echo
echo "=== Validation Chain Status Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1