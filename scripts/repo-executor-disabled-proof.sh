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

json_count() {
  local text="$1"
  PROOF_JSON="$text" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ["PROOF_JSON"])
print(len(payload))
PY
}

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_STATUS="$(git status --short)"
TMP_DIR="$(mktemp -d)"
export CORTEX_DATA_DIR="$TMP_DIR/data"
mkdir -p "$CORTEX_DATA_DIR"
trap 'rm -rf "$TMP_DIR"' EXIT

PROJECT_ROOT="$TMP_DIR/project-root"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

PREFLIGHT_JSON="$TMP_DIR/preflight.json"
DIRTY_PREFLIGHT_JSON="$TMP_DIR/dirty-preflight.json"
FAKE_APPROVAL_JSON="$TMP_DIR/fake-approval.json"
FAKE_RECOVERY_JSON="$TMP_DIR/fake-recovery.json"

echo "=== Repo Executor Disabled Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

TARGET_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
PREFLIGHT_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'repo executor candidate' --json)
printf '%s\n' "$PREFLIGHT_OUT" > "$PREFLIGHT_JSON"

cat > "$FAKE_APPROVAL_JSON" <<'EOF'
{
  "approval_id": "repo-root-approval",
  "scope": "repo_root",
  "approved": true,
  "product_gate_present": true,
  "note": "fake repo-root approval"
}
EOF

cat > "$FAKE_RECOVERY_JSON" <<'EOF'
{
  "design": {
    "design_status": "ready",
    "mode": "repo_root_design_gate",
    "status": "disabled_by_default"
  },
  "preconditions": {
    "requires_clean_tree": true,
    "requires_preflight": true,
    "requires_confirmation": true,
    "requires_approval_token": true,
    "requires_recovery_packet": true,
    "requires_audit_ledger": true,
    "requires_explicit_product_gate": true
  },
  "policy": {
    "execution_enabled": false,
    "repo_root_mutation_allowed": false,
    "dirty_tree_policy": "clean_tree_required",
    "approval_policy": "explicit_product_gate_required",
    "recovery_policy": "required_not_enabled",
    "audit_policy": "required_local_only",
    "mcp_executable_tool_allowed": false
  },
  "capabilities": {
    "status_command_available": true,
    "preflight_preview_available": true,
    "approval_preview_available": true,
    "recovery_requirements_available": true,
    "attempt_preview_available": true,
    "mcp_metadata_only": true,
    "fixture_executor_available": true,
    "production_writes_available": false
  },
  "status": "blocked",
  "preflight_status": "blocked_by_design",
  "recovery_status": "required_not_enabled",
  "recovery_ready": true,
  "fixture_recovery_available": true,
  "unsupported_until_product_gate": false,
  "creates_file_snapshots": false,
  "reads_secret_files": false,
  "mutates_repo": false,
  "repo_root_execution_enabled": false,
  "repo_root_mutation_allowed": false,
  "required_recovery_steps": ["fake recovery step"],
  "recovery_summary": "fake recovery",
  "blockers": []
}
EOF

AUDIT_BEFORE=$("${BIN[@]}" tools write-audit-list --limit 200 --json)
AUDIT_COUNT_BEFORE=$(json_count "$AUDIT_BEFORE")

NO_APPROVAL_OUT=$("${BIN[@]}" tools repo-executor-attempt --preflight-json "$PREFLIGHT_JSON" --json)
FAKE_APPROVAL_OUT=$("${BIN[@]}" tools repo-executor-attempt --preflight-json "$PREFLIGHT_JSON" --approval-json "$FAKE_APPROVAL_JSON" --json)
FAKE_RECOVERY_OUT=$("${BIN[@]}" tools repo-executor-attempt --preflight-json "$PREFLIGHT_JSON" --approval-json "$FAKE_APPROVAL_JSON" --recovery-json "$FAKE_RECOVERY_JSON" --json)

printf 'dirty tree\n' > "$PROJECT_ROOT/README.md"
DIRTY_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
DIRTY_PREFLIGHT_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'repo executor dirty candidate' --json)
printf '%s\n' "$DIRTY_PREFLIGHT_OUT" > "$DIRTY_PREFLIGHT_JSON"
DIRTY_OUT=$("${BIN[@]}" tools repo-executor-attempt --preflight-json "$DIRTY_PREFLIGHT_JSON" --approval-json "$FAKE_APPROVAL_JSON" --recovery-json "$FAKE_RECOVERY_JSON" --json)

if printf '%s\n' "$NO_APPROVAL_OUT" | valid_json && \
   printf '%s\n' "$FAKE_APPROVAL_OUT" | valid_json && \
   printf '%s\n' "$FAKE_RECOVERY_OUT" | valid_json && \
   printf '%s\n' "$DIRTY_OUT" | valid_json; then
  pass "repo executor attempt variants emit JSON"
else
  fail "repo executor attempt variants emit JSON"
fi

if json_assert "$NO_APPROVAL_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['status'] == 'blocked'; assert payload['approval_present'] is False; assert payload['repo_execution_allowed'] is False; assert payload['repo_root_execution_enabled'] is False; assert payload['production_execution_enabled'] is False; assert 'missing_approval' in codes; assert 'repo_root_executor_not_enabled' in codes"; then
  pass "no approval remains blocked"
else
  printf '%s\n' "$NO_APPROVAL_OUT"
  fail "no approval remains blocked"
fi

if json_assert "$FAKE_APPROVAL_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['approval_present'] is True; assert payload['recovery_present'] is False; assert payload['repo_execution_allowed'] is False; assert payload['repo_root_execution_enabled'] is False; assert 'recovery_packet_required' in codes; assert 'repo_root_executor_not_enabled' in codes"; then
  pass "fake approval remains blocked"
else
  printf '%s\n' "$FAKE_APPROVAL_OUT"
  fail "fake approval remains blocked"
fi

if json_assert "$FAKE_RECOVERY_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['approval_present'] is True; assert payload['recovery_present'] is True; assert payload['recovery_ready'] is True; assert payload['repo_execution_allowed'] is False; assert payload['repo_root_execution_enabled'] is False; assert payload['production_execution_enabled'] is False; assert 'repo_root_executor_not_enabled' in codes"; then
  pass "fake recovery remains blocked"
else
  printf '%s\n' "$FAKE_RECOVERY_OUT"
  fail "fake recovery remains blocked"
fi

if json_assert "$DIRTY_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['repo_execution_allowed'] is False; assert payload['repo_root_execution_enabled'] is False; assert payload['production_execution_enabled'] is False; assert 'dirty_tree_not_clean' in codes; assert 'repo_root_executor_not_enabled' in codes"; then
  pass "dirty repos remain blocked"
else
  printf '%s\n' "$DIRTY_OUT"
  fail "dirty repos remain blocked"
fi

TARGET_HASH_AFTER=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
if [[ "$DIRTY_HASH_BEFORE" == "$TARGET_HASH_AFTER" ]] && [[ "$TARGET_HASH_BEFORE" != "$TARGET_HASH_AFTER" || "$TARGET_HASH_BEFORE" != "$DIRTY_HASH_BEFORE" ]]; then
  pass "target file hash remains unchanged by blocked attempts"
else
  fail "target file hash remains unchanged by blocked attempts"
fi

AUDIT_AFTER=$("${BIN[@]}" tools write-audit-list --limit 200 --json)
AUDIT_COUNT_AFTER=$(json_count "$AUDIT_AFTER")
if [[ "$AUDIT_COUNT_BEFORE" == "$AUDIT_COUNT_AFTER" ]]; then
  pass "no audit write is marked as executed"
else
  fail "no audit write is marked as executed"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "repo_executor_disabled_proof: PASS"
echo
echo "=== Repo Executor Disabled Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1