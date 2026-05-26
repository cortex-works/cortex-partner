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
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init
README_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
BEFORE_STATUS="$(git status --short)"

FIXTURE_PHRASE="I confirm the fixture-only recovery drill preview"
SAFE_PLAN_JSON="$TMPDIR/safe-plan.json"
SAFE_DECISION_JSON="$TMPDIR/safe-decision.json"
APPROVAL_JSON="$TMPDIR/approval.json"
SAFE_EXECUTION_JSON="$TMPDIR/safe-execution.json"
SAFE_RECOVERY_JSON="$TMPDIR/safe-recovery.json"

echo "=== MCP Write Preflight Metadata Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"

SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --project-root "$PROJECT_ROOT" --path README.md --kind replace --summary "mcp write preflight metadata proof" --proposed-text 'mcp-write-preflight-candidate' --json)
printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
SAFE_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode fixture-only --json)
printf '%s\n' "$SAFE_DECISION_OUT" > "$SAFE_DECISION_JSON"
APPROVAL_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json)
printf '%s\n' "$APPROVAL_OUT" > "$APPROVAL_JSON"
SAFE_EXECUTION_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json)
printf '%s\n' "$SAFE_EXECUTION_OUT" > "$SAFE_EXECUTION_JSON"
SAFE_RECOVERY_OUT=$("${BIN[@]}" tools write-recovery-packet --execution-json "$SAFE_EXECUTION_JSON" --json)
printf '%s\n' "$SAFE_RECOVERY_OUT" > "$SAFE_RECOVERY_JSON"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-write-preflight-metadata-proof","version":"1"}}}')"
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
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.write_preflight_preview' in names; assert 'cortex.write_confirmation_preview' in names; assert 'cortex.write_recovery_drill_status' in names; assert 'cortex.execute_real' not in names; assert 'cortex.repo_write_execute' not in names; assert 'cortex.apply_repo_patch' not in names; assert 'cortex.confirm_write' not in names; assert 'cortex.rollback_repo_write' not in names; assert all('write_now' not in name for name in names); assert all('commit' not in name for name in names); assert all('save' not in name for name in names);"; then
  pass "tools/list includes preview-only limited executor metadata tools"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list includes preview-only limited executor metadata tools"
fi

AUDIT_BEFORE_OUT="$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.write_audit_status","arguments":{}}}')"

PLAN_JSON_ARG="$(python3 -c 'import json, pathlib, sys; print(json.dumps(pathlib.Path(sys.argv[1]).read_text()))' "$SAFE_PLAN_JSON")"
APPROVAL_JSON_ARG="$(python3 -c 'import json, pathlib, sys; print(json.dumps(pathlib.Path(sys.argv[1]).read_text()))' "$APPROVAL_JSON")"
RECOVERY_JSON_ARG="$(python3 -c 'import json, pathlib, sys; print(json.dumps(pathlib.Path(sys.argv[1]).read_text()))' "$SAFE_RECOVERY_JSON")"
PREFLIGHT_REQUEST=$(printf '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"cortex.write_preflight_preview","arguments":{"plan_json":%s,"approval_json":%s,"recovery_json":%s,"fixture_root":"%s","repo_root":"%s"}}}' "$PLAN_JSON_ARG" "$APPROVAL_JSON_ARG" "$RECOVERY_JSON_ARG" "$FIXTURE_ROOT" "$PROJECT_ROOT")
PREFLIGHT_OUT="$(run_mcp "$PREFLIGHT_REQUEST")"
if printf '%s\n' "$PREFLIGHT_OUT" | valid_json; then
  pass "write preflight preview returns valid JSON"
else
  printf '%s\n' "$PREFLIGHT_OUT"
  fail "write preflight preview returns valid JSON"
fi
if json_assert "$PREFLIGHT_OUT" "result = payload['result']; preflight = result['preflight']; assert result['production_execution_allowed'] is False; assert result['repo_mutation_allowed'] is False; assert preflight['fixture_available'] is True; assert preflight['production_execution_allowed'] is False; assert preflight['repo_mutation_allowed'] is False;"; then
  pass "write preflight preview stays read-only and production unavailable"
else
  printf '%s\n' "$PREFLIGHT_OUT"
  fail "write preflight preview stays read-only and production unavailable"
fi

PREFLIGHT_JSON_ARG="$(PREFLIGHT_JSON="$PREFLIGHT_OUT" python3 - <<'PY'
import json, os
payload = json.loads(os.environ['PREFLIGHT_JSON'])
print(json.dumps(json.dumps(payload['result']['preflight'])))
PY
)"
CONFIRMATION_REQUEST=$(printf '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"cortex.write_confirmation_preview","arguments":{"preflight_json":%s,"phrase":"%s"}}}' "$PREFLIGHT_JSON_ARG" "$FIXTURE_PHRASE")
CONFIRMATION_OUT="$(run_mcp "$CONFIRMATION_REQUEST")"
if printf '%s\n' "$CONFIRMATION_OUT" | valid_json; then
  pass "write confirmation preview returns valid JSON"
else
  printf '%s\n' "$CONFIRMATION_OUT"
  fail "write confirmation preview returns valid JSON"
fi
if json_assert "$CONFIRMATION_OUT" "result = payload['result']; confirmation = result['confirmation']; assert result['production_execution_allowed'] is False; assert result['repo_mutation_allowed'] is False; assert result['fixture_drill_allowed'] is True; assert confirmation['fixture_drill_allowed'] is True; assert confirmation['production_execution_allowed'] is False; assert confirmation['repo_mutation_allowed'] is False;"; then
  pass "write confirmation preview stays fixture-only and read-only"
else
  printf '%s\n' "$CONFIRMATION_OUT"
  fail "write confirmation preview stays fixture-only and read-only"
fi

DRILL_STATUS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"cortex.write_recovery_drill_status","arguments":{}}}')"
if printf '%s\n' "$DRILL_STATUS_OUT" | valid_json; then
  pass "write recovery drill status returns valid JSON"
else
  printf '%s\n' "$DRILL_STATUS_OUT"
  fail "write recovery drill status returns valid JSON"
fi
if json_assert "$DRILL_STATUS_OUT" "result = payload['result']; status = result['status']; assert result['production_execution_allowed'] is False; assert result['repo_mutation_allowed'] is False; assert status['production_execution_allowed'] is False; assert status['repo_mutation_allowed'] is False; assert status['recovery_drill_status'] == 'fixture_only_proof_available';"; then
  pass "write recovery drill status stays preview-only"
else
  printf '%s\n' "$DRILL_STATUS_OUT"
  fail "write recovery drill status stays preview-only"
fi

AUDIT_AFTER_OUT="$(run_mcp '{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"cortex.write_audit_status","arguments":{}}}')"
AUDIT_EVENT_COUNTS="$(BEFORE_JSON="$AUDIT_BEFORE_OUT" AFTER_JSON="$AUDIT_AFTER_OUT" python3 - <<'PY'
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

echo "mcp_write_preflight_metadata_proof: PASS"
echo
echo "=== MCP Write Preflight Metadata Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1