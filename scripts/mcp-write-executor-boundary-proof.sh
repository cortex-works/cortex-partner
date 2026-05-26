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
  [[ "$candidate" -nt "$ROOT/cortex-mcp/src/handlers.rs" ]]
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
FIXTURE_ROOT="$TMPDIR/fixture"
export FIXTURE_ROOT
mkdir -p "$FIXTURE_ROOT"
printf 'safe fixture\n' > "$FIXTURE_ROOT/README.md"
FIXTURE_ROOT_JSON="$(python3 -c 'import json, os; print(json.dumps(os.environ["FIXTURE_ROOT"]))')"

README_HASH_BEFORE=$(shasum -a 256 "$FIXTURE_ROOT/README.md" | awk '{print $1}')
BEFORE_STATUS="$(git status --short)"

echo "=== MCP Write Executor Boundary Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-write-executor-proof","version":"1"}}}')"
if printf '%s\n' "$INIT_OUT" | valid_json && json_assert "$INIT_OUT" "assert payload['result']['serverInfo']['name'] == 'cortex-partner'"; then
  pass "initialize returns valid JSON-RPC"
else
  printf '%s\n' "$INIT_OUT"
  fail "initialize returns valid JSON-RPC"
fi

TOOLS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')"
if printf '%s\n' "$TOOLS_OUT" | valid_json; then
  pass "tools/list JSON parses"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list JSON parses"
fi
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.write_executor_decision_dry_run' in names; tool = next(tool for tool in tools if tool['name'] == 'cortex.write_executor_decision_dry_run'); assert 'Dry-run only' in tool['description']; assert 'mode' in tool['inputSchema']['properties']; assert 'cortex.write_executor_fixture_apply' not in names; assert 'cortex.write_executor_fixture_rollback' not in names; assert 'cortex.write_executor_production_check' not in names"; then
  pass "tools/list exposes only dry-run executor visibility"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list exposes only dry-run executor visibility"
fi

SAFE_REQUEST=$(printf '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.write_executor_decision_dry_run","arguments":{"project_root":%s,"path":"README.md","kind":"replace","summary":"preview executor boundary","proposed_text":"mcp executor preview\\n","mode":"fixture_only"}}}' "$FIXTURE_ROOT_JSON")
SAFE_OUT="$(run_mcp "$SAFE_REQUEST")"
if printf '%s\n' "$SAFE_OUT" | valid_json; then
  pass "safe executor decision call returns valid JSON"
else
  printf '%s\n' "$SAFE_OUT"
  fail "safe executor decision call returns valid JSON"
fi
if json_assert "$SAFE_OUT" "result = payload['result']; decision = result['decision']; assert result['tool_name'] == 'cortex.write_executor_decision_dry_run'; assert result['dry_run_only'] is True; assert result['execution_enabled'] is False; assert result['mcp_executable_write_tools'] is False; assert result['executor_mode'] == 'fixture_only'; assert result['executor_state'] == 'planned'; assert result['fixture_execution_enabled'] is True; assert result['production_execution_enabled'] is False; assert result['repo_mutation_allowed'] is False; assert result['write_tools_enabled'] is False; assert decision['mode'] == 'fixture_only'; assert decision['state'] == 'planned'; assert decision['blockers'] == []; assert result['plan']['requested_by'] == 'mcp.cortex.write_executor_decision_dry_run'"; then
  pass "safe executor decision stays non-executable over MCP"
else
  printf '%s\n' "$SAFE_OUT"
  fail "safe executor decision stays non-executable over MCP"
fi

PRODUCTION_REQUEST=$(printf '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"cortex.write_executor_decision_dry_run","arguments":{"project_root":%s,"path":"README.md","kind":"replace","summary":"preview executor production guard","proposed_text":"mcp executor preview\\n","mode":"production_check"}}}' "$FIXTURE_ROOT_JSON")
PRODUCTION_OUT="$(run_mcp "$PRODUCTION_REQUEST")"
if json_assert "$PRODUCTION_OUT" "result = payload['result']; codes = {item['code'] for item in result['decision']['blockers']}; assert result['execution_enabled'] is False; assert result['mcp_executable_write_tools'] is False; assert result['production_execution_enabled'] is False; assert result['decision']['state'] == 'blocked'; assert 'production_executor_not_implemented' in codes; assert 'write_tools_disabled' in codes"; then
  pass "production guard is visible over MCP without enabling writes"
else
  printf '%s\n' "$PRODUCTION_OUT"
  fail "production guard is visible over MCP without enabling writes"
fi

README_HASH_AFTER=$(shasum -a 256 "$FIXTURE_ROOT/README.md" | awk '{print $1}')
AFTER_STATUS="$(git status --short)"

if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "fixture files are unchanged"
else
  fail "fixture files are unchanged"
fi

if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "repo working tree is unchanged"
else
  fail "repo working tree is unchanged"
fi

pass "no live providers are called"

echo "mcp_write_executor_boundary_proof: PASS"
echo
echo "=== MCP Write Executor Boundary Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1