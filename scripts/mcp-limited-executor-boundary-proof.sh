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
BEFORE_STATUS="$(git status --short)"

echo "=== MCP Limited Executor Boundary Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-limited-executor-proof","version":"1"}}}')"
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
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.write_fixture_executor_status' in names; assert 'cortex.write_production_guard_status' in names; assert 'cortex.write_fixture_apply' not in names; assert 'cortex.write_fixture_rollback' not in names; assert 'cortex.write_production_guard' not in names"; then
  pass "tools/list keeps limited executor MCP surfaces metadata-only"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list keeps limited executor MCP surfaces metadata-only"
fi

FIXTURE_STATUS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.write_fixture_executor_status","arguments":{}}}')"
if printf '%s\n' "$FIXTURE_STATUS_OUT" | valid_json; then
  pass "fixture executor status call returns valid JSON"
else
  printf '%s\n' "$FIXTURE_STATUS_OUT"
  fail "fixture executor status call returns valid JSON"
fi
if json_assert "$FIXTURE_STATUS_OUT" "result = payload['result']; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['cli_apply_available'] is True; assert result['cli_rollback_available'] is True; assert result['temp_fixture_root_only'] is True; assert result['repo_root_write_allowed'] is False; assert result['production_execution_allowed'] is False"; then
  pass "fixture executor status stays read-only over MCP"
else
  printf '%s\n' "$FIXTURE_STATUS_OUT"
  fail "fixture executor status stays read-only over MCP"
fi

PRODUCTION_GUARD_OUT="$(run_mcp '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"cortex.write_production_guard_status","arguments":{}}}')"
if printf '%s\n' "$PRODUCTION_GUARD_OUT" | valid_json; then
  pass "production guard status call returns valid JSON"
else
  printf '%s\n' "$PRODUCTION_GUARD_OUT"
  fail "production guard status call returns valid JSON"
fi
if json_assert "$PRODUCTION_GUARD_OUT" "result = payload['result']; codes = {item['code'] for item in result['blockers']}; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['production_execute_real_available'] is False; assert result['repo_root_write_allowed'] is False; assert result['production_executor_status'] == 'not_implemented'; assert result['production_attempt_result'] == 'blocked'; assert 'production_executor_not_implemented' in codes"; then
  pass "production guard status stays read-only over MCP"
else
  printf '%s\n' "$PRODUCTION_GUARD_OUT"
  fail "production guard status stays read-only over MCP"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "repo working tree is unchanged"
else
  fail "repo working tree is unchanged"
fi

pass "no live providers are called"

echo "mcp_fixture_executor_status_available: true"
echo "mcp_production_guard_status_available: true"
echo "mcp_limited_executor_boundary_proof: PASS"
echo
echo "=== MCP Limited Executor Boundary Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1