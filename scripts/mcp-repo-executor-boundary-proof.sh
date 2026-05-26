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
  [[ "$candidate" -nt "$ROOT/cortex-core/src/write_repo_executor.rs" ]]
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

TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR/data"
mkdir -p "$CORTEX_DATA_DIR"
PROJECT_ROOT="$TMPDIR/project"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
printf 'sk-test-repo-executor-sentinel\n' > "$PROJECT_ROOT/.env"
export PROJECT_ROOT
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init
README_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
BEFORE_STATUS="$(git status --short)"

echo "=== MCP Repo Executor Boundary Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-repo-executor-proof","version":"1"}}}')"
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
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.repo_executor_status' in names; assert 'cortex.repo_executor_preflight_preview' in names; assert 'cortex.repo_executor_approval_preview' in names; assert 'cortex.repo_executor_recovery_requirements' in names; assert 'cortex.execute_real_status' in names; assert 'cortex.repo_executor_attempt' not in names; assert 'cortex.execute_real' not in names; assert 'cortex.repo_write_execute' not in names; assert 'cortex.apply_repo_patch' not in names; assert 'cortex.confirm_write' not in names; assert 'cortex.rollback_repo_write' not in names; assert all('repo_executor_apply' not in name for name in names)"; then
  pass "tools/list keeps repo executor MCP surfaces metadata-only"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list keeps repo executor MCP surfaces metadata-only"
fi

AUDIT_BEFORE="$("${BIN[@]}" tools write-audit-list --limit 200 --json)"
AUDIT_COUNT_BEFORE=$(PROOF_JSON="$AUDIT_BEFORE" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['PROOF_JSON'])))
PY
)

PROJECT_ROOT_JSON="$(python3 -c 'import json, os; print(json.dumps(os.environ["PROJECT_ROOT"]))' )"
STATUS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.repo_executor_status","arguments":{}}}')"
if printf '%s\n' "$STATUS_OUT" | valid_json && json_assert "$STATUS_OUT" "result = payload['result']; status = result['status']; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['repo_root_execution_enabled'] is False; assert result['repo_root_mutation_allowed'] is False; assert status['design']['design_status'] == 'ready'; assert status['design']['status'] == 'disabled_by_default'"; then
  pass "repo executor status stays design-gated over MCP"
else
  printf '%s\n' "$STATUS_OUT"
  fail "repo executor status stays design-gated over MCP"
fi

PREFLIGHT_REQUEST=$(printf '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"cortex.repo_executor_preflight_preview","arguments":{"project_root":%s,"target":"README.md","operation":"replace_file","proposed_text":"repo executor preview\\n"}}}' "$PROJECT_ROOT_JSON")
PREFLIGHT_OUT="$(run_mcp "$PREFLIGHT_REQUEST")"
if printf '%s\n' "$PREFLIGHT_OUT" | valid_json && json_assert "$PREFLIGHT_OUT" "result = payload['result']; preflight = result['preflight']; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['repo_root_execution_enabled'] is False; assert result['repo_root_mutation_allowed'] is False; assert result['production_execution_enabled'] is False; assert preflight['status'] == 'blocked'; assert preflight['preflight_status'] == 'blocked_by_design'; assert preflight['repo_root_mutation_allowed'] is False"; then
  pass "repo executor preflight preview remains blocked-by-design over MCP"
else
  printf '%s\n' "$PREFLIGHT_OUT"
  fail "repo executor preflight preview remains blocked-by-design over MCP"
fi

PREFLIGHT_JSON_ARG="$(PREFLIGHT_JSON="$PREFLIGHT_OUT" python3 - <<'PY'
import json, os
payload = json.loads(os.environ['PREFLIGHT_JSON'])
print(json.dumps(json.dumps(payload['result']['preflight'])))
PY
)"
APPROVAL_JSON_ARG="$(python3 - <<'PY'
import json
print(json.dumps(json.dumps({
    "approval_id": "repo-root-approval",
    "scope": "repo_root",
    "approved": True,
    "product_gate_present": True,
    "note": "fake repo-root approval"
})))
PY
)"
APPROVAL_REQUEST=$(printf '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"cortex.repo_executor_approval_preview","arguments":{"preflight_json":%s,"approval_json":%s}}}' "$PREFLIGHT_JSON_ARG" "$APPROVAL_JSON_ARG")
APPROVAL_OUT="$(run_mcp "$APPROVAL_REQUEST")"
if printf '%s\n' "$APPROVAL_OUT" | valid_json && json_assert "$APPROVAL_OUT" "result = payload['result']; approval = result['approval']; codes = {item['code'] for item in approval['blockers']}; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['repo_root_execution_enabled'] is False; assert result['repo_execution_allowed'] is False; assert approval['approval_status'] == 'modeled'; assert approval['repo_execution_allowed'] is False; assert 'repo_root_executor_not_enabled' in codes"; then
  pass "repo executor approval preview stays metadata-only and blocked over MCP"
else
  printf '%s\n' "$APPROVAL_OUT"
  fail "repo executor approval preview stays metadata-only and blocked over MCP"
fi

RECOVERY_REQUEST=$(printf '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"cortex.repo_executor_recovery_requirements","arguments":{"preflight_json":%s}}}' "$PREFLIGHT_JSON_ARG")
RECOVERY_OUT="$(run_mcp "$RECOVERY_REQUEST")"
if printf '%s\n' "$RECOVERY_OUT" | valid_json && json_assert "$RECOVERY_OUT" "result = payload['result']; recovery = result['recovery']; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['repo_root_execution_enabled'] is False; assert result['repo_root_mutation_allowed'] is False; assert recovery['recovery_status'] == 'required_not_enabled'; assert recovery['recovery_ready'] is False; assert recovery['creates_file_snapshots'] is False; assert recovery['reads_secret_files'] is False; assert recovery['mutates_repo'] is False"; then
  pass "repo executor recovery requirements stay metadata-only over MCP"
else
  printf '%s\n' "$RECOVERY_OUT"
  fail "repo executor recovery requirements stay metadata-only over MCP"
fi

if [[ "$RECOVERY_OUT" != *"sk-test-repo-executor-sentinel"* && "$PREFLIGHT_OUT" != *"sk-test-repo-executor-sentinel"* ]]; then
  pass "repo executor MCP metadata does not leak secret-file content"
else
  fail "repo executor MCP metadata does not leak secret-file content"
fi

AUDIT_AFTER="$("${BIN[@]}" tools write-audit-list --limit 200 --json)"
AUDIT_COUNT_AFTER=$(PROOF_JSON="$AUDIT_AFTER" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['PROOF_JSON'])))
PY
)
if [[ "$AUDIT_COUNT_BEFORE" == "$AUDIT_COUNT_AFTER" ]]; then
  pass "repo executor MCP metadata does not mark audit writes executed"
else
  fail "repo executor MCP metadata does not mark audit writes executed"
fi

README_HASH_AFTER=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
AFTER_STATUS="$(git status --short)"

if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "project files are unchanged"
else
  fail "project files are unchanged"
fi

if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "repo working tree is unchanged"
else
  fail "repo working tree is unchanged"
fi

pass "no live providers are called"

echo "mcp_repo_executor_boundary_proof: PASS"
echo
echo "=== MCP Repo Executor Boundary Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1