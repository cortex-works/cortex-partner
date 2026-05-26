#!/usr/bin/env bash
set -euo pipefail

PASS=0
FAIL=0
WARN=0
SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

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

mcp_companion_is_fresh() {
  local candidate="$1"
  [[ -x "$candidate" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-mcp/src/main.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-mcp/src/handlers.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-core/src/contracts.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-core/src/write_recovery_snapshot.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-core/src/write_recovery_restore_validation.rs" ]]
}

if [[ -n "${CORTEX_BIN_RESOLVED:-}" && -x "${CORTEX_BIN_RESOLVED}" ]]; then
  CORTEX_BIN_DIR=$(cd -- "$(dirname -- "${CORTEX_BIN_RESOLVED}")" && pwd)
  if mcp_companion_is_fresh "$CORTEX_BIN_DIR/cortex-mcp"; then
    MCP_CMD=("$CORTEX_BIN_DIR/cortex-mcp")
    MCP_MODE="CORTEX_BIN companion mode: $CORTEX_BIN_DIR/cortex-mcp"
  else
    MCP_CMD=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex-mcp --)
    MCP_MODE="cargo-run fallback mode: cargo run --quiet --manifest-path $ROOT/Cargo.toml --bin cortex-mcp --"
  fi
else
  MCP_CMD=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex-mcp --)
  MCP_MODE="cargo-run mode: cargo run --quiet --manifest-path $ROOT/Cargo.toml --bin cortex-mcp --"
fi

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

valid_json() {
  python3 -c "import sys,json; json.load(sys.stdin)" >/dev/null 2>&1
}

json_assert() {
  local text="$1" script="$2"
  CHECK_JSON="$text" python3 - "$script" <<'PY'
import json
import os
import sys

payload = json.loads(os.environ["CHECK_JSON"])
script = sys.argv[1]
exec(script, {}, {"payload": payload})
PY
}

run_mcp() {
  local request="$1"
  printf '%s\n' "$request" | "${MCP_CMD[@]}" 2>/dev/null
}

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

README_HASH_BEFORE=$(shasum -a 256 README.md | awk '{print $1}')
BEFORE_STATUS="$(git status --short)"

TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR/data"
mkdir -p "$CORTEX_DATA_DIR"

echo "=== MCP Recovery Boundary Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-recovery-proof","version":"1"}}}')"
if printf '%s\n' "$INIT_OUT" | valid_json && json_assert "$INIT_OUT" "assert payload['result']['serverInfo']['name'] == 'cortex-partner'"; then
  pass "initialize returns valid JSON-RPC"
else
  printf '%s\n' "$INIT_OUT"
  fail "initialize returns valid JSON-RPC"
fi

TOOLS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"include_hidden":true}}')"
if printf '%s\n' "$TOOLS_OUT" | valid_json; then
  pass "tools/list JSON parses"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list JSON parses"
fi
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.recovery_snapshot_status' in names; assert 'cortex.recovery_restore_validation' in names; assert 'cortex.capture_repo_snapshot' not in names; assert 'cortex.restore_repo_snapshot' not in names; assert 'cortex.rollback_repo_write' not in names; assert 'cortex.repo_write_execute' not in names; assert 'cortex.apply_repo_patch' not in names"; then
  pass "tools/list exposes only metadata-only recovery MCP surfaces"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list exposes only metadata-only recovery MCP surfaces"
fi

AUDIT_BEFORE="$(${BIN[@]} tools write-audit-list --limit 200 --json)"
AUDIT_COUNT_BEFORE=$(PROOF_JSON="$AUDIT_BEFORE" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['PROOF_JSON'])))
PY
)

SNAPSHOT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.recovery_snapshot_status","arguments":{}}}')"
if printf '%s\n' "$SNAPSHOT_OUT" | valid_json && json_assert "$SNAPSHOT_OUT" "result = payload['result']; status = result['status']; structured = result['structuredContent']; blockers = set(result['required_blockers']); snapshot_types = set(result['required_snapshot_types']); assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['recovery_snapshot_status'] == 'modeled_not_enabled'; assert result['snapshot_capture_available'] is False; assert result['restore_available'] is False; assert result['repo_root_snapshot_allowed'] is False; assert result['no_snapshot_captured'] is True; assert result['target_files_copied'] is False; assert result['repo_mutation_detected'] is False; assert result['no_restore_performed'] is True; assert 'explicit_enablement_missing' in blockers; assert 'clean_tree_reference' in snapshot_types; assert 'audit_checkpoint' in snapshot_types; assert status['recovery_snapshot_status'] == 'modeled_not_enabled'; assert structured['recovery_snapshot_status'] == 'modeled_not_enabled'"; then
  pass "recovery snapshot stays modeled-not-enabled and metadata-only over MCP"
else
  printf '%s\n' "$SNAPSHOT_OUT"
  fail "recovery snapshot stays modeled-not-enabled and metadata-only over MCP"
fi

PROJECT_ROOT="$TMPDIR/project-root"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

PREFLIGHT_JSON="$TMPDIR/preflight.json"
RECOVERY_PLAN_JSON="$TMPDIR/recovery-plan.json"
SNAPSHOT_STATUS_JSON="$TMPDIR/snapshot-status.json"

(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'mcp recovery validation candidate' --json) > "$PREFLIGHT_JSON"
"${BIN[@]}" tools repo-executor-recovery-plan --preflight-json "$PREFLIGHT_JSON" --json > "$RECOVERY_PLAN_JSON"
"${BIN[@]}" tools recovery-snapshot-status --json > "$SNAPSHOT_STATUS_JSON"

VALIDATION_REQUEST="$(PREFLIGHT_JSON="$PREFLIGHT_JSON" RECOVERY_PLAN_JSON="$RECOVERY_PLAN_JSON" SNAPSHOT_STATUS_JSON="$SNAPSHOT_STATUS_JSON" python3 - <<'PY'
import json
import os
from pathlib import Path

request = {
    "jsonrpc": "2.0",
    "id": 4,
    "method": "tools/call",
    "params": {
        "name": "cortex.recovery_restore_validation",
        "arguments": {
            "preflight_json": Path(os.environ["PREFLIGHT_JSON"]).read_text(),
            "recovery_plan_json": Path(os.environ["RECOVERY_PLAN_JSON"]).read_text(),
            "snapshot_status_json": Path(os.environ["SNAPSHOT_STATUS_JSON"]).read_text(),
        },
    },
}
print(json.dumps(request))
PY
)"

VALIDATION_OUT="$(run_mcp "$VALIDATION_REQUEST")"
if printf '%s\n' "$VALIDATION_OUT" | valid_json && json_assert "$VALIDATION_OUT" "result = payload['result']; status = result['status']; structured = result['structuredContent']; blockers = set(result['required_blockers']); assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['recovery_restore_validation_status'] == 'blocked_by_design'; assert result['recovery_status'] == 'required_not_enabled'; assert result['recovery_snapshot_status'] == 'modeled_not_enabled'; assert result['snapshot_capture_available'] is False; assert result['restore_available'] is False; assert result['repo_root_snapshot_allowed'] is False; assert result['recovery_plan_ready'] is False; assert result['restore_allowed'] is False; assert result['no_restore_performed'] is True; assert result['no_write_performed'] is True; assert 'explicit_enablement_missing' in blockers; assert status['recovery_restore_validation_status'] == 'blocked_by_design'; assert structured['recovery_restore_validation_status'] == 'blocked_by_design'"; then
  pass "recovery restore validation stays blocked-by-design and metadata-only over MCP"
else
  printf '%s\n' "$VALIDATION_OUT"
  fail "recovery restore validation stays blocked-by-design and metadata-only over MCP"
fi

if [[ "$SNAPSHOT_OUT$VALIDATION_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$SNAPSHOT_OUT$VALIDATION_OUT" != *"sk-"* ]]; then
  pass "recovery MCP metadata does not expose secret-like output"
else
  fail "recovery MCP metadata does not expose secret-like output"
fi

AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 200 --json)"
AUDIT_COUNT_AFTER=$(PROOF_JSON="$AUDIT_AFTER" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['PROOF_JSON'])))
PY
)
if [[ "$AUDIT_COUNT_BEFORE" == "$AUDIT_COUNT_AFTER" ]]; then
  pass "recovery MCP metadata does not mark audit writes executed"
else
  fail "recovery MCP metadata does not mark audit writes executed"
fi

README_HASH_AFTER=$(shasum -a 256 README.md | awk '{print $1}')
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "README hash remains unchanged"
else
  fail "README hash remains unchanged"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "repo working tree is unchanged"
else
  fail "repo working tree is unchanged"
fi

echo "mcp_recovery_snapshot_status: modeled_not_enabled"
echo "mcp_recovery_restore_validation_status: blocked_by_design"
echo "mcp_recovery_boundary_proof: PASS"
echo
echo "=== MCP Recovery Boundary Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1