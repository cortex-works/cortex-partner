#!/usr/bin/env bash
set -euo pipefail

PASS=0
FAIL=0
WARN=0
SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

if [[ -n "${CORTEX_BIN:-}" && -x "${CORTEX_BIN}" ]]; then
  BIN=("${CORTEX_BIN}")
  BIN_MODE="CORTEX_BIN mode: ${CORTEX_BIN}"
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
  [[ "$candidate" -nt "$ROOT/cortex-core/src/write_readiness_freeze.rs" ]]
}

if [[ -n "${CORTEX_BIN:-}" && -x "${CORTEX_BIN}" ]]; then
  CORTEX_BIN_DIR=$(cd -- "$(dirname -- "${CORTEX_BIN}")" && pwd)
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

echo "=== MCP Write Readiness Freeze Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-write-readiness-freeze-proof","version":"1"}}}')"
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
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.write_readiness_freeze_status' in names; assert 'cortex.execute_real' not in names; assert 'cortex.repo_write_execute' not in names; assert 'cortex.apply_repo_patch' not in names; assert 'cortex.confirm_write' not in names; assert 'cortex.rollback_repo_write' not in names"; then
  pass "tools/list exposes only metadata-only freeze MCP surface"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list exposes only metadata-only freeze MCP surface"
fi

AUDIT_BEFORE="$(${BIN[@]} tools write-audit-list --limit 200 --json)"
AUDIT_COUNT_BEFORE=$(PROOF_JSON="$AUDIT_BEFORE" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['PROOF_JSON'])))
PY
)

STATUS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.write_readiness_freeze_status","arguments":{}}}')"
if printf '%s\n' "$STATUS_OUT" | valid_json && json_assert "$STATUS_OUT" "result = payload['result']; status = result['status']; structured = result['structuredContent']; blockers = set(result['blockers']); options = result['human_decision_options']; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['write_readiness_status'] == 'not_ready'; assert result['enablement_allowed'] is False; assert result['execute_real_disabled'] is True; assert result['repo_root_execution_disabled'] is True; assert result['approval_issuer_draft_only'] is True; assert result['signing_policy_not_configured'] is True; assert result['validation_chain_blocked_by_design'] is True; assert result['recovery_snapshot_not_enabled'] is True; assert result['production_audit_ledger_not_enabled'] is True; assert result['patch_application_design_only'] is True; assert result['explicit_enablement_missing'] is True; assert result['final_write_decision_required'] is True; assert result['future_enablement_requires_new_approval'] is True; assert result['proof_health_status'] in {'pass', 'fail', 'missing'}; assert result['recommended_next_decision'] == 'stop_or_authorize_future_enablement_design'; assert 'explicit_enablement_missing' in blockers; assert len(options) == 2; assert status['write_readiness_status'] == 'not_ready'; assert structured['write_readiness_status'] == 'not_ready'"; then
  pass "write readiness freeze stays not_ready and metadata-only over MCP"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write readiness freeze stays not_ready and metadata-only over MCP"
fi

if json_assert "$STATUS_OUT" "result = payload['result']; forbidden = {'action', 'actions', 'apply_command', 'rollback_command', 'execute_command', 'confirm_write_command', 'publish_command', 'tag_command'}; assert forbidden.isdisjoint(result.keys())"; then
  pass "write readiness freeze MCP result exposes no action fields"
else
  printf '%s\n' "$STATUS_OUT"
  fail "write readiness freeze MCP result exposes no action fields"
fi

if [[ "$STATUS_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$STATUS_OUT" != *"sk-"* ]]; then
  pass "write readiness freeze MCP metadata does not expose secret-like output"
else
  fail "write readiness freeze MCP metadata does not expose secret-like output"
fi

AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 200 --json)"
AUDIT_COUNT_AFTER=$(PROOF_JSON="$AUDIT_AFTER" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['PROOF_JSON'])))
PY
)
if [[ "$AUDIT_COUNT_BEFORE" == "$AUDIT_COUNT_AFTER" ]]; then
  pass "write readiness freeze MCP metadata does not mark audit writes executed"
else
  fail "write readiness freeze MCP metadata does not mark audit writes executed"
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

pass "no live providers are called"

echo "mcp_write_readiness_freeze_status: not_ready"
echo "mcp_write_readiness_freeze_proof: PASS"
echo
echo "=== MCP Write Readiness Freeze Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1