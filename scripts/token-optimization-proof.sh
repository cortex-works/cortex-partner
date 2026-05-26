#!/usr/bin/env bash
# Token Optimization Proof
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

json_field() {
  local text="$1" field="$2"
  TOKEN_JSON="$text" python3 - "$field" <<'PY'
import json
import os
import sys

field = sys.argv[1]
payload = json.loads(os.environ.get("TOKEN_JSON", "{}"))
value = payload.get(field, "")
print(value if not isinstance(value, bool) else str(value).lower())
PY
}

json_number_ge() {
  local text="$1" field="$2" threshold="$3"
  TOKEN_JSON="$text" python3 - "$field" "$threshold" <<'PY'
import json
import os
import sys

field = sys.argv[1]
threshold = float(sys.argv[2])
payload = json.loads(os.environ.get("TOKEN_JSON", "{}"))
value = float(payload.get(field, 0))
raise SystemExit(0 if value >= threshold else 1)
PY
}

json_assert() {
  local text="$1" script="$2"
  TOKEN_JSON="$text" python3 - "$script" <<'PY'
import json
import os
import sys

payload = json.loads(os.environ["TOKEN_JSON"])
script = sys.argv[1]
exec(script, {}, {"payload": payload})
PY
}

SECRET_RE='SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}'
COMPACT_WORKFLOW_STATUS="FAIL"
CONTEXT_BUDGET_STATUS="FAIL"
MCP_COMPACT_STATUS="FAIL"
REPO_LARGE_STATUS="FAIL"
DIFF_LARGE_STATUS="FAIL"
COMMAND_SURFACE_REFERENCE_STATUS="FAIL"

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

check_partner_benchmark() {
  local scenario="$1" status_var="$2"
  local out status input_reduction total_reduction compact_results

  echo "--- compact partner workflow benchmark: $scenario ---"
  out=""
  if out=$("${BIN[@]}" partner benchmark-tokens --scenario "$scenario" --use-tools --large --partner-workflow --json 2>&1); then
    printf '%s\n' "$out"
    if printf '%s\n' "$out" | valid_json; then
      pass "$scenario benchmark JSON parses"
    else
      fail "$scenario benchmark JSON parses"
    fi
  else
    printf '%s\n' "$out"
    fail "$scenario benchmark command"
  fi

  status="$(json_field "$out" compact_partner_workflow_proof 2>/dev/null || echo FAIL)"
  input_reduction="$(json_field "$out" input_reduction_percent 2>/dev/null || echo 0)"
  total_reduction="$(json_field "$out" total_reduction_percent 2>/dev/null || echo 0)"
  compact_results="$(json_field "$out" compact_tool_results_used 2>/dev/null || echo 0)"

  if json_number_ge "$out" compact_tool_results_used 1; then
    pass "$scenario used compact tool results ($compact_results)"
  else
    fail "$scenario did not use compact tool results"
  fi

  if json_number_ge "$out" input_reduction_percent 25; then
    pass "$scenario input reduction >=25% (${input_reduction}%)"
  else
    fail "$scenario input reduction below 25% (${input_reduction}%)"
  fi

  case "$status" in
    PASS)
      pass "$scenario compact proof PASS (${input_reduction}% input, ${total_reduction}% total)"
      ;;
    PARTIAL)
      warn "$scenario compact proof PARTIAL (${input_reduction}% input, ${total_reduction}% total)"
      ;;
    *)
      fail "$scenario compact proof failed ($status)"
      ;;
  esac

  printf -v "$status_var" '%s' "$status"
  BENCH_JOINED+=$'\n'
  BENCH_JOINED+="$out"
}

BENCH_JOINED=""


echo "=== Token Optimization Proof ==="
echo "$BIN_MODE"

echo "--- command surface reference ---"
if [[ -x "$SCRIPT_DIR/partner-command-surface-proof.sh" ]]; then
  pass "partner command surface proof is available"
  COMMAND_SURFACE_REFERENCE_STATUS="PASS"
else
  fail "partner command surface proof is available"
fi

echo "--- compact workflow output ---"
WORKFLOW_OUT=""
if WORKFLOW_OUT=$("${BIN[@]}" partner workflow --all --mock-tools --json 2>&1); then
  if printf '%s\n' "$WORKFLOW_OUT" | valid_json; then
    pass "workflow --all JSON parses"
  else
    fail "workflow --all JSON parses"
  fi
  if json_assert "$WORKFLOW_OUT" "assert len(payload) == 10; assert all(x.get('compact_context_pack') for x in payload); assert all(x.get('compact_context_tokens', 0) >= 0 for x in payload); assert all(x.get('raw_context_avoided_tokens', 0) >= 0 for x in payload)"; then
    pass "workflow --all exposes 10 compact budgeted packs"
    COMPACT_WORKFLOW_STATUS=PASS
  else
    fail "workflow --all compact budgeted packs"
  fi
else
  printf '%s\n' "$WORKFLOW_OUT"
  fail "workflow --all command"
fi

echo "--- context budget checks ---"
BUDGET_REPO=""
BUDGET_DIFF=""
if BUDGET_REPO=$("${BIN[@]}" partner budget --workflow repo_summary --json 2>&1) && \
   BUDGET_DIFF=$("${BIN[@]}" partner budget --workflow diff_triage --max-input-tokens 2000 --json 2>&1); then
  if printf '%s\n' "$BUDGET_REPO" | valid_json && printf '%s\n' "$BUDGET_DIFF" | valid_json; then
    pass "context budget JSON parses"
  else
    fail "context budget JSON parses"
  fi
  if json_assert "$BUDGET_REPO" "d = payload['budget_decision']; assert d['used_tokens'] <= d['tool_context_budget']; assert payload['compact_context_pack']['workflow_ready_for_model'] is True" && \
     json_assert "$BUDGET_DIFF" "d = payload['budget_decision']; assert d['used_tokens'] <= d['tool_context_budget']; assert d['max_input_tokens'] == 2000; assert d['tool_context_budget'] <= d['max_input_tokens']; assert payload['compact_context_pack']['workflow_ready_for_model'] is True"; then
    pass "context budgets stay within caps"
    CONTEXT_BUDGET_STATUS=PASS
  else
    fail "context budgets stay within caps"
  fi
else
  printf '%s\n%s\n' "$BUDGET_REPO" "$BUDGET_DIFF"
  fail "context budget commands"
fi

check_partner_benchmark repo_summary_large REPO_LARGE_STATUS
check_partner_benchmark diff_triage_large DIFF_LARGE_STATUS

echo "--- route checks ---"
ROUTE_JOINED=""
for workflow in repo_summary diff_triage provider_health_report; do
  ROUTE_OUT=""
  if ROUTE_OUT=$("${BIN[@]}" partner route --workflow "$workflow" --json 2>&1); then
    ROUTE_JOINED+=$'\n'
    ROUTE_JOINED+="$ROUTE_OUT"
    if printf '%s\n' "$ROUTE_OUT" | valid_json; then
      pass "route JSON parses: $workflow"
    else
      fail "route JSON parses: $workflow"
    fi
    if json_assert "$ROUTE_OUT" "assert payload['selected_provider']; assert payload['selected_model']; assert payload['selected_mode']; assert isinstance(payload['tools_first'], bool); assert isinstance(payload['fallback_chain'], list); assert isinstance(payload['rejected_candidates'], list); assert payload['budget_decision']['used_tokens'] <= payload['budget_decision']['tool_context_budget']"; then
      pass "budget-aware route JSON has compact budget decision: $workflow"
    else
      fail "budget-aware route JSON has compact budget decision: $workflow"
    fi
  else
    printf '%s\n' "$ROUTE_OUT"
    fail "route command: $workflow"
  fi
done

echo "--- MCP compact structured result ---"
echo "$MCP_MODE"
MCP_OUT=""
if MCP_OUT=$(printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"project.git.status","arguments":{}}}' | "${MCP_CMD[@]}" 2>/dev/null); then
  if printf '%s\n' "$MCP_OUT" | valid_json; then
    pass "MCP compact call JSON parses"
  else
    fail "MCP compact call JSON parses"
  fi
  if json_assert "$MCP_OUT" "result = payload['result']; assert result['structuredContent'] == result['compact_result']; assert result['compact_result']['token_estimate'] > 0; assert any(item.get('type') == 'resource_link' for item in result['content'])"; then
    pass "MCP compact structuredContent matches compact_result"
    MCP_COMPACT_STATUS=PASS
  else
    fail "MCP compact structuredContent matches compact_result"
  fi
else
  printf '%s\n' "$MCP_OUT"
  fail "MCP compact call command"
fi

if printf '%s\n%s\n%s\n%s\n%s\n%s\n' "$WORKFLOW_OUT" "$BUDGET_REPO" "$BUDGET_DIFF" "$BENCH_JOINED" "$ROUTE_JOINED" "$MCP_OUT" | grep -qiE "$SECRET_RE"; then
  fail "no secrets"
else
  pass "no secrets"
fi

echo "command_surface_reference: $COMMAND_SURFACE_REFERENCE_STATUS"
echo "compact_workflow_proof: $COMPACT_WORKFLOW_STATUS"
echo "context_budget_proof: $CONTEXT_BUDGET_STATUS"
echo "mcp_compact_result_proof: $MCP_COMPACT_STATUS"
echo "repo_summary_large_proof: $REPO_LARGE_STATUS"
echo "diff_triage_large_proof: $DIFF_LARGE_STATUS"
echo "token_estimate_note: estimates are heuristic and validate relative compactness, not tokenizer-exact billing"

echo ""
echo "=== Token Optimization Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[ "$FAIL" -eq 0 ] || exit 1
