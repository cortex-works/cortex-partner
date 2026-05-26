#!/usr/bin/env bash
# Partner Context Budget Proof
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
scope = {"payload": payload}
exec(script, {}, scope)
PY
}

SECRET_RE='SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}'
WORKFLOWS=(
  repo_summary
  diff_triage
  bug_investigation_readonly
  failing_test_triage
  code_search_and_explain
  provider_health_report
  release_readiness_check
  docs_consistency_check
  dependency_surface_review
  mcp_tool_audit
)

COMPACT_WORKFLOW_STATUS=FAIL
CONTEXT_BUDGET_STATUS=FAIL
MCP_COMPACT_STATUS=FAIL
COMMAND_SURFACE_STATUS=FAIL

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

echo "=== Partner Context Budget Proof ==="
echo "$BIN_MODE"

echo "--- command surface baseline ---"
COMMAND_SURFACE_OUT=""
if COMMAND_SURFACE_OUT=$("$SCRIPT_DIR/partner-command-surface-proof.sh" 2>&1); then
  if printf '%s\n' "$COMMAND_SURFACE_OUT" | grep -q 'partner_command_surface_proof: PASS'; then
    pass "partner command surface proof passes"
    COMMAND_SURFACE_STATUS=PASS
  else
    printf '%s\n' "$COMMAND_SURFACE_OUT"
    fail "partner command surface proof passes"
  fi
else
  printf '%s\n' "$COMMAND_SURFACE_OUT"
  fail "partner command surface proof command"
fi

echo "--- planner coverage ---"
PLAN_JOINED=""
for workflow in "${WORKFLOWS[@]}"; do
  OUT=""
  if OUT=$("${BIN[@]}" partner plan --workflow "$workflow" --json 2>&1); then
    PLAN_JOINED+=$'\n'
    PLAN_JOINED+="$OUT"
    if printf '%s\n' "$OUT" | valid_json; then
      pass "plan JSON parses: $workflow"
    else
      fail "plan JSON parses: $workflow"
    fi
    if json_assert "$OUT" "assert payload['workflow_id'] == '$workflow'; assert payload['selected_tools'] or payload['mode'] == 'no_tools'; assert payload['context_budget_tokens'] > 0; assert payload['estimated_input_tokens'] > 0"; then
      pass "plan fields: $workflow"
    else
      fail "plan fields: $workflow"
    fi
  else
    printf '%s\n' "$OUT"
    fail "plan command: $workflow"
  fi
done

echo "--- compact workflow packs ---"
WORKFLOW_OUT=""
if WORKFLOW_OUT=$("${BIN[@]}" partner workflow --all --mock-tools --json 2>&1); then
  if printf '%s\n' "$WORKFLOW_OUT" | valid_json; then
    pass "workflow --all JSON parses"
  else
    fail "workflow --all JSON parses"
  fi
  if json_assert "$WORKFLOW_OUT" "assert len(payload) == 10; assert all(item.get('compact_context_pack') for item in payload); assert all(item.get('budget_decision') for item in payload); assert all(item.get('workflow_ready_for_model') is True for item in payload)"; then
    pass "workflow --all has 10 budgeted compact packs"
    COMPACT_WORKFLOW_STATUS=PASS
  else
    fail "workflow --all budgeted compact packs"
  fi
else
  printf '%s\n' "$WORKFLOW_OUT"
  fail "workflow --all command"
fi

echo "--- context budgets ---"
BUDGET_JOINED=""
for args in "repo_summary" "diff_triage --max-input-tokens 2000"; do
  OUT=""
  # shellcheck disable=SC2206
  PARTS=($args)
  if OUT=$("${BIN[@]}" partner budget --workflow "${PARTS[0]}" "${PARTS[@]:1}" --json 2>&1); then
    BUDGET_JOINED+=$'\n'
    BUDGET_JOINED+="$OUT"
    if printf '%s\n' "$OUT" | valid_json; then
      pass "budget JSON parses: $args"
    else
      fail "budget JSON parses: $args"
    fi
    if json_assert "$OUT" "decision = payload['budget_decision']; assert decision['used_tokens'] <= decision['tool_context_budget']; assert payload['compact_context_pack']['compact_context_tokens'] == decision['used_tokens']; assert payload['compact_context_pack']['raw_context_avoided_tokens'] >= 0"; then
      pass "budget stays within cap: $args"
    else
      fail "budget stays within cap: $args"
    fi
    if [[ "${PARTS[0]}" == "diff_triage" ]]; then
      if json_assert "$OUT" "decision = payload['budget_decision']; assert decision['max_input_tokens'] == 2000; assert decision['tool_context_budget'] <= decision['max_input_tokens']"; then
        pass "budget override respected: $args"
      else
        fail "budget override respected: $args"
      fi
    fi
  else
    printf '%s\n' "$OUT"
    fail "budget command: $args"
  fi
done
if [[ "$FAIL" -eq 0 ]]; then CONTEXT_BUDGET_STATUS=PASS; fi

echo "--- budget-aware routes ---"
ROUTE_JOINED=""
for workflow in repo_summary diff_triage provider_health_report; do
  OUT=""
  if OUT=$("${BIN[@]}" partner route --workflow "$workflow" --json 2>&1); then
    ROUTE_JOINED+=$'\n'
    ROUTE_JOINED+="$OUT"
    if printf '%s\n' "$OUT" | valid_json; then
      pass "route JSON parses: $workflow"
    else
      fail "route JSON parses: $workflow"
    fi
    if json_assert "$OUT" "assert payload['selected_provider']; assert payload['selected_model']; assert payload['selected_mode']; assert isinstance(payload['tools_first'], bool); assert isinstance(payload['fallback_chain'], list); assert isinstance(payload['rejected_candidates'], list); assert payload['budget_decision']['used_tokens'] <= payload['budget_decision']['tool_context_budget']"; then
      pass "route fields: $workflow"
    else
      fail "route fields: $workflow"
    fi
  else
    printf '%s\n' "$OUT"
    fail "route command: $workflow"
  fi
done

echo "--- MCP compact structuredContent ---"
echo "$MCP_MODE"
MCP_OUT=""
if MCP_OUT=$(printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"project.git.status","arguments":{}}}' | "${MCP_CMD[@]}" 2>/dev/null); then
  if printf '%s\n' "$MCP_OUT" | valid_json; then
    pass "MCP tools/call JSON parses"
  else
    fail "MCP tools/call JSON parses"
  fi
  if json_assert "$MCP_OUT" "result = payload['result']; assert result['compact_result']['kind'] == 'git_status'; assert result['structuredContent'] == result['compact_result']; assert result['content'][0]['text']; assert any(item.get('type') == 'resource_link' for item in result['content'])"; then
    pass "MCP compact structuredContent present"
    MCP_COMPACT_STATUS=PASS
  else
    fail "MCP compact structuredContent present"
  fi
else
  printf '%s\n' "$MCP_OUT"
  fail "MCP tools/call command"
fi

if printf '%s\n%s\n%s\n%s\n%s\n' "$COMMAND_SURFACE_OUT" "$PLAN_JOINED" "$WORKFLOW_OUT" "$BUDGET_JOINED" "$ROUTE_JOINED" | grep -qiE "$SECRET_RE"; then
  fail "no secrets"
else
  pass "no secrets"
fi

echo "command_surface_proof: $COMMAND_SURFACE_STATUS"
echo "compact_workflow_proof: $COMPACT_WORKFLOW_STATUS"
echo "context_budget_proof: $CONTEXT_BUDGET_STATUS"
echo "mcp_compact_result_proof: $MCP_COMPACT_STATUS"
echo "token_estimate_note: estimates are heuristic and validate relative compactness, not tokenizer-exact billing"

echo ""
echo "=== Partner Context Budget Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[ "$FAIL" -eq 0 ] || exit 1
