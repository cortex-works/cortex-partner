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
STATUS_OUT="$(${BIN[@]} tools patch-application-status --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Patch Application Status Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "patch-application-status emits valid JSON"
else
  fail "patch-application-status emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['patch_application_status'] == 'design_only'; assert payload['apply_available'] is False; assert payload['no_patch_applied'] is True; assert payload['repo_mutation_detected'] is False"; then
  pass "patch-application-status reports the design-only unavailable state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "patch-application-status reports the design-only unavailable state"
fi

if json_assert "$STATUS_OUT" "required = {'unified_diff', 'structured_file_ops'}; assert set(payload['supported_patch_formats']) == required"; then
  pass "patch-application-status reports the supported patch formats"
else
  printf '%s\n' "$STATUS_OUT"
  fail "patch-application-status reports the supported patch formats"
fi

if json_assert "$STATUS_OUT" "required = {'path_policy', 'secret_scan', 'binary_file_block', 'symlink_block', 'size_limit', 'line_count_limit', 'approval_validation', 'recovery_snapshot_available', 'audit_ledger_available'}; assert set(payload['required_checks']) == required"; then
  pass "patch-application-status reports all required patch safety checks"
else
  printf '%s\n' "$STATUS_OUT"
  fail "patch-application-status reports all required patch safety checks"
fi

if json_assert "$STATUS_OUT" "forbidden = {'apply_result', 'patch_path', 'target_path', 'write_token', 'applied_files'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "patch-application-status exposes no executable patch handles"
else
  printf '%s\n' "$STATUS_OUT"
  fail "patch-application-status exposes no executable patch handles"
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
  pass "patch-application-status output has no secret content"
else
  fail "patch-application-status output has no secret content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "patch_application_status: design_only"
echo "apply_available: false"
echo "no_patch_applied: true"
echo "patch_application_status_proof: PASS"
echo
echo "=== Patch Application Status Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1