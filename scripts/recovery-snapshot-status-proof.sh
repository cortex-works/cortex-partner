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
STATUS_OUT="$(${BIN[@]} tools recovery-snapshot-status --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Recovery Snapshot Status Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "recovery-snapshot-status emits valid JSON"
else
  fail "recovery-snapshot-status emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['recovery_snapshot_status'] == 'modeled_not_enabled'; assert payload['snapshot_capture_available'] is False; assert payload['restore_available'] is False; assert payload['repo_root_snapshot_allowed'] is False; assert payload['no_snapshot_captured'] is True; assert payload['target_files_copied'] is False; assert payload['repo_mutation_detected'] is False; assert payload['no_restore_performed'] is True"; then
  pass "recovery-snapshot-status reports the modeled but unavailable state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "recovery-snapshot-status reports the modeled but unavailable state"
fi

if json_assert "$STATUS_OUT" "required = {'clean_tree_reference', 'pre_patch_file_hashes', 'file_content_snapshot', 'git_status_snapshot', 'audit_checkpoint'}; assert required.issubset(set(payload['required_snapshot_types']))"; then
  pass "recovery-snapshot-status reports all required snapshot types"
else
  printf '%s\n' "$STATUS_OUT"
  fail "recovery-snapshot-status reports all required snapshot types"
fi

if json_assert "$STATUS_OUT" "forbidden = {'snapshot_id', 'snapshot_path', 'restore_id', 'captured_files', 'copied_targets'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "recovery-snapshot-status exposes no capture or restore artifact handles"
else
  printf '%s\n' "$STATUS_OUT"
  fail "recovery-snapshot-status exposes no capture or restore artifact handles"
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
  pass "recovery-snapshot-status output has no secret content"
else
  fail "recovery-snapshot-status output has no secret content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "recovery_snapshot_status: modeled_not_enabled"
echo "snapshot_capture_available: false"
echo "restore_available: false"
echo "repo_root_snapshot_allowed: false"
echo "recovery_snapshot_status_proof: PASS"
echo
echo "=== Recovery Snapshot Status Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1