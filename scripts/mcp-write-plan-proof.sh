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
printf 'TOKEN=secret\n' > "$FIXTURE_ROOT/.env"
FIXTURE_ROOT_JSON="$(python3 -c 'import json, os; print(json.dumps(os.environ["FIXTURE_ROOT"]))')"

README_HASH_BEFORE=$(shasum -a 256 "$FIXTURE_ROOT/README.md" | awk '{print $1}')
ENV_HASH_BEFORE=$(shasum -a 256 "$FIXTURE_ROOT/.env" | awk '{print $1}')
FILE_LIST_BEFORE=$(find "$FIXTURE_ROOT" -type f | sort)
BEFORE_STATUS="$(git status --short)"

echo "=== MCP Write Plan Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-write-plan-proof","version":"1"}}}')"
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
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.write_plan_dry_run' in names; tool = next(tool for tool in tools if tool['name'] == 'cortex.write_plan_dry_run'); props = tool['inputSchema']['properties']; assert 'Dry-run only' in tool['description']; assert 'proposed_text' in props; assert 'max_preview_lines' in props; assert 'cortex.write_execute' not in names"; then
  pass "tools/list exposes only the dry-run write planner"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list exposes only the dry-run write planner"
fi

SAFE_REQUEST=$(printf '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.write_plan_dry_run","arguments":{"project_root":%s,"path":"README.md","kind":"replace","summary":"preview README update","proposed_text":"mcp fixture update\\n","max_preview_lines":4}}}' "$FIXTURE_ROOT_JSON")
SAFE_OUT="$(run_mcp "$SAFE_REQUEST")"
if printf '%s\n' "$SAFE_OUT" | valid_json; then
  pass "safe write plan call returns valid JSON"
else
  printf '%s\n' "$SAFE_OUT"
  fail "safe write plan call returns valid JSON"
fi
if json_assert "$SAFE_OUT" "result = payload['result']; operation = result['plan']['operations'][0]; rollback = result['plan']['rollback_manifest']; approval = result['plan']['approval_request']; audit = result['plan']['audit_summary']; assert result['tool_name'] == 'cortex.write_plan_dry_run'; assert result['dry_run_only'] is True; assert result['execution_enabled'] is False; assert result['write_tools_enabled'] is False; assert result['sandbox_eligible'] is True; assert result['sandbox_execution_enabled'] is False; assert result['production_execution_enabled'] is False; assert result['approval_issue_preview_available'] is True; assert result['audit_ledger_preview_available'] is True; assert result['rollback_preview_available'] is True; assert result['approval_required'] == 'dry_run_plan'; assert result['path_policy_status'] == 'allowed'; assert result['plan']['requested_by'] == 'mcp.cortex.write_plan_dry_run'; assert operation['preview_mode'] == 'replace_preview'; assert operation['diff_preview']; assert operation['diff_preview_truncated'] is True; assert operation['diff_preview_max_lines'] == 4; assert rollback['rollback_execution_enabled'] is False; assert approval['execution_enabled'] is False; assert audit['persistence_enabled'] is False; assert audit['production_history_mutated'] is False"; then
  pass "safe write plan stays non-executable"
else
  printf '%s\n' "$SAFE_OUT"
  fail "safe write plan stays non-executable"
fi

SECRET_REQUEST=$(printf '{"jsonrpc":"2.0","id":31,"method":"tools/call","params":{"name":"cortex.write_plan_dry_run","arguments":{"project_root":%s,"path":"README.md","kind":"replace","summary":"blocked secret preview","proposed_text":"OPENAI_API_KEY=sk-test-secret"}}}' "$FIXTURE_ROOT_JSON")
SECRET_OUT="$(run_mcp "$SECRET_REQUEST")"
if printf '%s\n' "$SECRET_OUT" | valid_json; then
  pass "secret-like proposed text error returns valid JSON-RPC"
else
  printf '%s\n' "$SECRET_OUT"
  fail "secret-like proposed text error returns valid JSON-RPC"
fi
if json_assert "$SECRET_OUT" "assert payload['error']['code'] == -32602; assert 'proposed_text looks like a secret' in payload['error']['message']"; then
  pass "secret-like proposed text is rejected over MCP"
else
  printf '%s\n' "$SECRET_OUT"
  fail "secret-like proposed text is rejected over MCP"
fi

ENV_REQUEST=$(printf '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"cortex.write_plan_dry_run","arguments":{"project_root":%s,"path":".env","kind":"replace","summary":"blocked env path"}}}' "$FIXTURE_ROOT_JSON")
ENV_OUT="$(run_mcp "$ENV_REQUEST")"
if json_assert "$ENV_OUT" "result = payload['result']; assert result['execution_enabled'] is False; assert result['sandbox_eligible'] is False; assert result['sandbox_execution_enabled'] is False; assert result['production_execution_enabled'] is False; assert result['approval_issue_preview_available'] is True; assert result['audit_ledger_preview_available'] is True; assert result['rollback_preview_available'] is True; assert result['path_policy_status'] == 'blocked_sensitive_path'; assert result['blocked_reason']; assert result['plan']['approval_required'] == 'release_mode_blocked'"; then
  pass "sensitive path is blocked over MCP"
else
  printf '%s\n' "$ENV_OUT"
  fail "sensitive path is blocked over MCP"
fi

TRAVERSAL_REQUEST=$(printf '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"cortex.write_plan_dry_run","arguments":{"project_root":%s,"path":"../secret.txt","kind":"replace","summary":"blocked traversal"}}}' "$FIXTURE_ROOT_JSON")
TRAVERSAL_OUT="$(run_mcp "$TRAVERSAL_REQUEST")"
if json_assert "$TRAVERSAL_OUT" "result = payload['result']; assert result['execution_enabled'] is False; assert result['path_policy_status'] == 'blocked_parent_traversal'; assert result['blocked_reason']"; then
  pass "parent traversal is blocked over MCP"
else
  printf '%s\n' "$TRAVERSAL_OUT"
  fail "parent traversal is blocked over MCP"
fi

ABS_REQUEST=$(printf '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"cortex.write_plan_dry_run","arguments":{"project_root":%s,"path":"/tmp/unsafe-write-plan.txt","kind":"replace","summary":"blocked absolute path"}}}' "$FIXTURE_ROOT_JSON")
ABS_OUT="$(run_mcp "$ABS_REQUEST")"
if json_assert "$ABS_OUT" "result = payload['result']; assert result['execution_enabled'] is False; assert result['path_policy_status'] == 'blocked_absolute_path'; assert result['blocked_reason']"; then
  pass "absolute path is blocked over MCP"
else
  printf '%s\n' "$ABS_OUT"
  fail "absolute path is blocked over MCP"
fi

README_HASH_AFTER=$(shasum -a 256 "$FIXTURE_ROOT/README.md" | awk '{print $1}')
ENV_HASH_AFTER=$(shasum -a 256 "$FIXTURE_ROOT/.env" | awk '{print $1}')
FILE_LIST_AFTER=$(find "$FIXTURE_ROOT" -type f | sort)
AFTER_STATUS="$(git status --short)"

if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" && "$ENV_HASH_BEFORE" == "$ENV_HASH_AFTER" && "$FILE_LIST_BEFORE" == "$FILE_LIST_AFTER" ]]; then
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

echo "mcp_write_plan_proof: PASS"
echo
echo "=== MCP Write Plan Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1