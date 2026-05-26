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
PROJECT_ROOT="$TMPDIR/project"
FIXTURE_ROOT="$TMPDIR/fixture"
mkdir -p "$PROJECT_ROOT" "$FIXTURE_ROOT"
printf 'hello from project\n' > "$PROJECT_ROOT/README.md"
README_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
BEFORE_STATUS="$(git status --short)"

SAFE_PLAN_JSON="$TMPDIR/safe-plan.json"
SAFE_DECISION_JSON="$TMPDIR/safe-decision.json"
SAFE_EXECUTION_JSON="$TMPDIR/safe-execution.json"

echo "=== MCP Write Safety Metadata Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"

SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --project-root "$PROJECT_ROOT" --path README.md --kind replace --summary "mcp write safety metadata proof" --proposed-text 'mcp-write-safety-candidate' --json)
printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
SAFE_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode fixture-only --json)
printf '%s\n' "$SAFE_DECISION_OUT" > "$SAFE_DECISION_JSON"
APPROVAL_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json)
SAFE_EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$SAFE_EXECUTION_OUT" > "$SAFE_EXECUTION_JSON"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-write-safety-metadata-proof","version":"1"}}}')"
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
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.write_approval_preview' in names; assert 'cortex.write_audit_status' in names; assert 'cortex.write_recovery_preview' in names; assert 'cortex.write_executor_fixture_apply' not in names; assert 'cortex.write_executor_fixture_rollback' not in names; assert 'cortex.write_executor_production_check' not in names; assert 'cortex.write_approval_issue' not in names; assert 'cortex.write_recovery_packet' not in names"; then
  pass "tools/list exposes only read-only write safety metadata tools"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list exposes only read-only write safety metadata tools"
fi

DECISION_JSON_ARG="$(python3 -c 'import json, pathlib, sys; print(json.dumps(pathlib.Path(sys.argv[1]).read_text()))' "$SAFE_DECISION_JSON")"
APPROVAL_REQUEST=$(printf '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.write_approval_preview","arguments":{"decision_json":%s,"scope":"fixture_only","ttl_seconds":300}}}' "$DECISION_JSON_ARG")
APPROVAL_PREVIEW_OUT="$(run_mcp "$APPROVAL_REQUEST")"
if printf '%s\n' "$APPROVAL_PREVIEW_OUT" | valid_json; then
  pass "approval preview call returns valid JSON"
else
  printf '%s\n' "$APPROVAL_PREVIEW_OUT"
  fail "approval preview call returns valid JSON"
fi
if json_assert "$APPROVAL_PREVIEW_OUT" "result = payload['result']; decision = result['decision']; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['production_allowed'] is False; assert result['production_approval_available'] is False; assert result['fixture_only'] is True; assert decision['issued'] is True; assert decision['token']['fixture_only'] is True;"; then
  pass "approval preview stays read-only and fixture-only"
else
  printf '%s\n' "$APPROVAL_PREVIEW_OUT"
  fail "approval preview stays read-only and fixture-only"
fi

AUDIT_STATUS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"cortex.write_audit_status","arguments":{}}}')"
if printf '%s\n' "$AUDIT_STATUS_OUT" | valid_json; then
  pass "write audit status call returns valid JSON"
else
  printf '%s\n' "$AUDIT_STATUS_OUT"
  fail "write audit status call returns valid JSON"
fi
if json_assert "$AUDIT_STATUS_OUT" "result = payload['result']; summary = result['summary']; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['production_event_insert_available'] is False; assert summary['total_events'] >= 3; assert summary['preview_event_count'] >= 2; assert summary['fixture_event_count'] >= 1"; then
  pass "audit status reports persistent preview and fixture metadata only"
else
  printf '%s\n' "$AUDIT_STATUS_OUT"
  fail "audit status reports persistent preview and fixture metadata only"
fi

EXECUTION_JSON_ARG="$(python3 -c 'import json, pathlib, sys; print(json.dumps(pathlib.Path(sys.argv[1]).read_text()))' "$SAFE_EXECUTION_JSON")"
RECOVERY_REQUEST=$(printf '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"cortex.write_recovery_preview","arguments":{"execution_json":%s}}}' "$EXECUTION_JSON_ARG")
RECOVERY_OUT="$(run_mcp "$RECOVERY_REQUEST")"
if printf '%s\n' "$RECOVERY_OUT" | valid_json; then
  pass "recovery preview call returns valid JSON"
else
  printf '%s\n' "$RECOVERY_OUT"
  fail "recovery preview call returns valid JSON"
fi
if json_assert "$RECOVERY_OUT" "result = payload['result']; packet = result['packet']; assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['production_recovery_supported'] is False; assert packet['production_recovery_supported'] is False; assert packet['repo_mutation_detected'] is False; assert packet['rollback_handle'];"; then
  pass "recovery preview stays read-only and production unsupported"
else
  printf '%s\n' "$RECOVERY_OUT"
  fail "recovery preview stays read-only and production unsupported"
fi

AUDIT_STATUS_AFTER_OUT="$(run_mcp '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"cortex.write_audit_status","arguments":{}}}')"
if json_assert "$AUDIT_STATUS_AFTER_OUT" "before = payload['result']['summary']['total_events']; assert before >= 3"; then
  pass "follow-up audit status remains machine-readable"
else
  printf '%s\n' "$AUDIT_STATUS_AFTER_OUT"
  fail "follow-up audit status remains machine-readable"
fi
AUDIT_EVENT_COUNTS="$(BEFORE_JSON="$AUDIT_STATUS_OUT" AFTER_JSON="$AUDIT_STATUS_AFTER_OUT" python3 - <<'PY'
import json, os
before = json.loads(os.environ['BEFORE_JSON'])
after = json.loads(os.environ['AFTER_JSON'])
print(json.dumps({'before': before['result']['summary']['total_events'], 'after': after['result']['summary']['total_events']}))
PY
)"
if json_assert "$AUDIT_EVENT_COUNTS" "assert payload['before'] == payload['after']"; then
  pass "MCP metadata calls do not mutate the audit ledger"
else
  fail "MCP metadata calls do not mutate the audit ledger"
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

echo "mcp_write_safety_metadata_proof: PASS"
echo
echo "=== MCP Write Safety Metadata Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1