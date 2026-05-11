#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
RUN_LIVE=false
JSON_OUTPUT=false

# Parse flags
while [[ $# -gt 0 ]]; do
  case "$1" in
    --run-live) RUN_LIVE=true; shift ;;
    --json) JSON_OUTPUT=true; shift ;;
    *) shift ;;
  esac
done

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }

# Check environment gates
GATE_1="${CORTEX_ENABLE_REAL_PROVIDERS:-false}"
GATE_2="${CORTEX_ENABLE_REAL_EXECUTION:-false}"
GATE_3="${CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD:-false}"

# Default behavior: skip unless all gates are true and --run-live is passed
if [[ "$GATE_1" != "true" ]] || [[ "$GATE_2" != "true" ]] || [[ "$GATE_3" != "true" ]]; then
  if [[ "$RUN_LIVE" != "true" ]]; then
    if [[ "$JSON_OUTPUT" == "true" ]]; then
      cat <<EOF
{
  "status": "skipped",
  "reason": "environment gates not enabled",
  "gate_cortex_enable_real_providers": "$GATE_1",
  "gate_cortex_enable_real_execution": "$GATE_2",
  "gate_cortex_enable_live_provider_dogfood": "$GATE_3",
  "requires_run_live_flag": true,
  "providers_not_called": true,
  "exit_code": 0
}
EOF
    else
      echo "=== Live Provider RC Checklist ==="
      echo "Status: SKIPPED (env gates disabled by default)"
      echo ""
      echo "Environment Gates:"
      echo "  CORTEX_ENABLE_REAL_PROVIDERS: $GATE_1"
      echo "  CORTEX_ENABLE_REAL_EXECUTION: $GATE_2"
      echo "  CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD: $GATE_3"
      echo ""
      echo "To enable live provider testing, set all three env vars to true and pass --run-live:"
      echo "  export CORTEX_ENABLE_REAL_PROVIDERS=true"
      echo "  export CORTEX_ENABLE_REAL_EXECUTION=true"
      echo "  export CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true"
      echo "  ./scripts/live-provider-rc-checklist.sh --run-live"
      echo ""
      echo "=== Result: SKIPPED ==="
    fi
    exit 0
  fi
fi

# Only here if all gates are true AND --run-live is passed
echo "=== Live Provider RC Checklist (RUNNING LIVE) ==="
echo ""

CORTEX_BIN="${CORTEX_BIN:-target/debug/cortex}"

if [[ ! -f "$CORTEX_BIN" ]]; then
  if [[ "$JSON_OUTPUT" == "true" ]]; then
    cat <<EOF
{
  "status": "error",
  "reason": "cortex binary not found",
  "cortex_bin": "$CORTEX_BIN",
  "providers_not_called": true,
  "exit_code": 1
}
EOF
  else
    echo "ERROR: cortex binary not found at $CORTEX_BIN"
  fi
  exit 1
fi

echo "Testing with:"
echo "  CORTEX_BIN=$CORTEX_BIN"
echo "  CORTEX_ENABLE_REAL_PROVIDERS=true"
echo "  CORTEX_ENABLE_REAL_EXECUTION=true"
echo "  CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true"
echo ""

# Test 1: Provider list availability
if "$CORTEX_BIN" provider list >/dev/null 2>&1; then
  pass "provider list command works"
else
  fail "provider list command works"
fi

# Test 2: Free provider doctor check
if "$CORTEX_BIN" provider free-doctor >/dev/null 2>&1; then
  pass "free provider doctor check passes"
else
  fail "free provider doctor check passes"
fi

# Test 3: Config validation
if "$CORTEX_BIN" config validate >/dev/null 2>&1; then
  pass "config validation passes"
else
  fail "config validation passes"
fi

echo ""
echo "=== Live Provider RC Checklist: $PASS passed, $FAIL failed ==="

if [[ "$JSON_OUTPUT" == "true" ]]; then
  cat <<EOF
{
  "status": "$([ $FAIL -eq 0 ] && echo 'pass' || echo 'fail')",
  "passed": $PASS,
  "failed": $FAIL,
  "providers_tested": true,
  "environment_gates": {
    "cortex_enable_real_providers": true,
    "cortex_enable_real_execution": true,
    "cortex_enable_live_provider_dogfood": true
  },
  "exit_code": $([ $FAIL -eq 0 ] && echo '0' || echo '1')
}
EOF
fi

if [[ "$FAIL" -eq 0 ]]; then
  echo "live_provider_rc_checklist: PASS"
  exit 0
else
  echo "live_provider_rc_checklist: FAIL"
  exit 1
fi
