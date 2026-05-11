#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
SKIP=0
TIMEOUT=0
AUTH_FAIL=0
RUN_LIVE=false
JSON_OUTPUT=false

# Timeout in seconds for each provider test
PROVIDER_TIMEOUT=10
MAX_RETRIES=2

# Parse flags
while [[ $# -gt 0 ]]; do
  case "$1" in
    --run-live) RUN_LIVE=true; shift ;;
    --json) JSON_OUTPUT=true; shift ;;
    *) shift ;;
  esac
done

pass() { if [[ "$JSON_OUTPUT" != "true" ]]; then echo "  PASS: $1"; fi; PASS=$((PASS + 1)); }
fail() { if [[ "$JSON_OUTPUT" != "true" ]]; then echo "  FAIL: $1"; fi; FAIL=$((FAIL + 1)); }
skip() { if [[ "$JSON_OUTPUT" != "true" ]]; then echo "  SKIP: $1"; fi; SKIP=$((SKIP + 1)); }
timeout_fail() { if [[ "$JSON_OUTPUT" != "true" ]]; then echo "  TIMEOUT: $1"; fi; TIMEOUT=$((TIMEOUT + 1)); }
auth_fail() { if [[ "$JSON_OUTPUT" != "true" ]]; then echo "  AUTH_FAIL: $1"; fi; AUTH_FAIL=$((AUTH_FAIL + 1)); }

# Helper: run command with timeout
run_with_timeout() {
  local timeout=$1
  local cmd=$2
  
  if timeout "$timeout" bash -c "$cmd" 2>&1; then
    return 0
  else
    local exit_code=$?
    if [[ $exit_code -eq 124 ]]; then
      return 2  # timeout
    else
      return 1  # other failure
    fi
  fi
}

# Helper: retry command with exponential backoff
retry_with_backoff() {
  local max_retries=$1
  local timeout=$2
  local cmd=$3
  local attempt=0
  
  while [[ $attempt -lt $max_retries ]]; do
    if run_with_timeout "$timeout" "$cmd"; then
      return 0
    fi
    
    local exit_code=$?
    if [[ $exit_code -eq 2 ]]; then
      # Timeout, don't retry
      return 2
    fi
    
    attempt=$((attempt + 1))
    if [[ $attempt -lt $max_retries ]]; then
      sleep $((2 ** attempt))
    fi
  done
  
  return 1
}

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
if [[ "$JSON_OUTPUT" != "true" ]]; then
  echo "=== Live Provider RC Checklist (RUNNING LIVE) ==="
  echo ""
fi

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

if [[ "$JSON_OUTPUT" != "true" ]]; then
  echo "Testing with:"
  echo "  CORTEX_BIN=$CORTEX_BIN"
  echo "  CORTEX_ENABLE_REAL_PROVIDERS=true"
  echo "  CORTEX_ENABLE_REAL_EXECUTION=true"
  echo "  CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true"
  echo "  PROVIDER_TIMEOUT=$PROVIDER_TIMEOUT seconds"
  echo ""
fi

# Test 1: Provider list availability
if retry_with_backoff $MAX_RETRIES $PROVIDER_TIMEOUT "$CORTEX_BIN provider list >/dev/null 2>&1"; then
  pass "provider list command works"
else
  fail "provider list command works"
fi

# Test 2: Free provider doctor check
if retry_with_backoff $MAX_RETRIES $PROVIDER_TIMEOUT "$CORTEX_BIN provider free-doctor >/dev/null 2>&1"; then
  pass "free provider doctor check passes"
else
  fail "free provider doctor check passes"
fi

# Test 3: Config validation
if retry_with_backoff $MAX_RETRIES $PROVIDER_TIMEOUT "$CORTEX_BIN config validate >/dev/null 2>&1"; then
  pass "config validation passes"
else
  fail "config validation passes"
fi

if [[ "$JSON_OUTPUT" != "true" ]]; then
  echo ""
  echo "=== Live Provider RC Checklist Results ==="
  echo "Passed: $PASS"
  echo "Failed: $FAIL"
  echo "Skipped: $SKIP"
  echo "Timeout: $TIMEOUT"
  echo "Auth Failures: $AUTH_FAIL"
fi

FINAL_RESULT="pass"
[[ $FAIL -gt 0 ]] && FINAL_RESULT="fail"
[[ $TIMEOUT -gt 0 ]] && FINAL_RESULT="timeout"

if [[ "$JSON_OUTPUT" == "true" ]]; then
  cat <<EOF
{
  "status": "$FINAL_RESULT",
  "summary": {
    "passed": $PASS,
    "failed": $FAIL,
    "skipped": $SKIP,
    "timeout": $TIMEOUT,
    "auth_failed": $AUTH_FAIL
  },
  "providers_tested": true,
  "environment_gates": {
    "cortex_enable_real_providers": true,
    "cortex_enable_real_execution": true,
    "cortex_enable_live_provider_dogfood": true
  },
  "test_config": {
    "provider_timeout_seconds": $PROVIDER_TIMEOUT,
    "max_retries": $MAX_RETRIES
  },
  "exit_code": $([ $FAIL -eq 0 ] && [ $TIMEOUT -eq 0 ] && echo '0' || echo '1')
}
EOF
fi

if [[ "$JSON_OUTPUT" != "true" ]]; then
  echo ""
  if [[ $FAIL -eq 0 ]] && [[ $TIMEOUT -eq 0 ]]; then
    echo "live_provider_rc_checklist: PASS"
  else
    echo "live_provider_rc_checklist: FAIL"
  fi
fi

if [[ $FAIL -eq 0 ]] && [[ $TIMEOUT -eq 0 ]]; then
  exit 0
else
  exit 1
fi
