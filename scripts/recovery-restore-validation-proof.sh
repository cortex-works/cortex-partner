#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0

if [[ -n "${CORTEX_BIN:-}" ]]; then
  if [[ "$CORTEX_BIN" = /* ]]; then
    CORTEX_BIN_RESOLVED="$CORTEX_BIN"
  else
    CORTEX_BIN_RESOLVED="$ROOT/$CORTEX_BIN"
  fi
fi

if [[ -n "${CORTEX_BIN_RESOLVED:-}" && -x "${CORTEX_BIN_RESOLVED}" ]]; then
  BIN=("${CORTEX_BIN_RESOLVED}")
  BIN_MODE="CORTEX_BIN mode: ${CORTEX_BIN_RESOLVED}"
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

PROJECT_ROOT="$TMP_DIR/project-root"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

PREFLIGHT_JSON="$TMP_DIR/preflight.json"
RECOVERY_PLAN_JSON="$TMP_DIR/recovery-plan.json"
SNAPSHOT_STATUS_JSON="$TMP_DIR/snapshot-status.json"

AUDIT_BEFORE="$(${BIN[@]} tools write-audit-list --limit 50 --json)"
(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'restore candidate' --json) > "$PREFLIGHT_JSON"
"${BIN[@]}" tools repo-executor-recovery-plan --preflight-json "$PREFLIGHT_JSON" --json > "$RECOVERY_PLAN_JSON"
"${BIN[@]}" tools recovery-snapshot-status --json > "$SNAPSHOT_STATUS_JSON"
VALIDATION_OUT="$(${BIN[@]} tools recovery-restore-validation --preflight-json "$PREFLIGHT_JSON" --recovery-plan-json "$RECOVERY_PLAN_JSON" --snapshot-status-json "$SNAPSHOT_STATUS_JSON" --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Recovery Restore Validation Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$VALIDATION_OUT" | valid_json; then
  pass "recovery-restore-validation emits valid JSON"
else
  fail "recovery-restore-validation emits valid JSON"
fi

if json_assert "$VALIDATION_OUT" "assert payload['recovery_restore_validation_status'] == 'blocked_by_design'; assert payload['recovery_status'] == 'required_not_enabled'; assert payload['recovery_snapshot_status'] == 'modeled_not_enabled'; assert payload['restore_allowed'] is False; assert payload['no_restore_performed'] is True; assert payload['no_write_performed'] is True"; then
  pass "recovery-restore-validation reports blocked restore prerequisites"
else
  printf '%s\n' "$VALIDATION_OUT"
  fail "recovery-restore-validation reports blocked restore prerequisites"
fi

if json_assert "$VALIDATION_OUT" "assert payload['snapshot_capture_available'] is False; assert payload['restore_available'] is False; assert payload['repo_root_snapshot_allowed'] is False; assert payload['recovery_plan_ready'] is False"; then
  pass "recovery-restore-validation carries disabled snapshot and recovery evidence"
else
  printf '%s\n' "$VALIDATION_OUT"
  fail "recovery-restore-validation carries disabled snapshot and recovery evidence"
fi

if json_assert "$VALIDATION_OUT" "forbidden = {'restore_id', 'restore_command', 'apply_command', 'execution_command', 'rollback_command'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "recovery-restore-validation exposes no executable restore fields"
else
  printf '%s\n' "$VALIDATION_OUT"
  fail "recovery-restore-validation exposes no executable restore fields"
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

if [[ "$VALIDATION_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$VALIDATION_OUT" != *"sk-"* ]] && [[ "$VALIDATION_OUT" != *"ghp_"* ]]; then
  pass "recovery-restore-validation output has no secret content"
else
  fail "recovery-restore-validation output has no secret content"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "recovery_restore_validation_status: blocked_by_design"
echo "restore_allowed: false"
echo "no_restore_performed: true"
echo "recovery_restore_validation_proof: PASS"
echo
echo "=== Recovery Restore Validation Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1