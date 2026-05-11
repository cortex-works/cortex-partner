#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
SKIP=0
TIMEOUT_COUNT=0
AUTH_FAIL=0
RUN_LIVE=false
JSON_OUTPUT=false

PROVIDER_TIMEOUT=180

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
timeout_fail() { if [[ "$JSON_OUTPUT" != "true" ]]; then echo "  TIMEOUT: $1"; fi; TIMEOUT_COUNT=$((TIMEOUT_COUNT + 1)); }
auth_fail() { if [[ "$JSON_OUTPUT" != "true" ]]; then echo "  AUTH_FAIL: $1"; fi; AUTH_FAIL=$((AUTH_FAIL + 1)); }

redact_secrets() {
  sed -E \
    -e 's/sk-[A-Za-z0-9_-]{16,}/sk-REDACTED/g' \
    -e 's/AIza[0-9A-Za-z_-]{20,}/AIzaREDACTED/g' \
    -e 's/ghp_[A-Za-z0-9]{20,}/ghp_REDACTED/g' \
    -e 's/(api[_-]?key|token|secret|password)[[:space:]]*[:=][[:space:]]*[^[:space:]]+/\1=REDACTED/Ig'
}

run_script_with_timeout() {
  local script_path="$1"
  local timeout_secs="$2"
  local output_file="$3"

  if timeout "$timeout_secs" bash "$script_path" >"$output_file" 2>&1; then
    return 0
  fi

  local exit_code=$?
  if [[ "$exit_code" -eq 124 ]]; then
    return 124
  fi
  return "$exit_code"
}

GATE_1="${CORTEX_ENABLE_REAL_PROVIDERS:-false}"
GATE_2="${CORTEX_ENABLE_REAL_EXECUTION:-false}"
GATE_3="${CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD:-false}"

if [[ "$GATE_1" != "true" ]] || [[ "$GATE_2" != "true" ]] || [[ "$GATE_3" != "true" ]] || [[ "$RUN_LIVE" != "true" ]]; then
  local_reason="env gates disabled"
  if [[ "$GATE_1" == "true" && "$GATE_2" == "true" && "$GATE_3" == "true" && "$RUN_LIVE" != "true" ]]; then
    local_reason="missing --run-live flag"
  fi

  if [[ "$JSON_OUTPUT" == "true" ]]; then
    cat <<JSON
{
  "status": "skipped",
  "reason": "$local_reason",
  "gate_cortex_enable_real_providers": "$GATE_1",
  "gate_cortex_enable_real_execution": "$GATE_2",
  "gate_cortex_enable_live_provider_dogfood": "$GATE_3",
  "requires_run_live_flag": true,
  "providers_not_called": true,
  "exit_code": 0
}
JSON
  else
    echo "=== Live Provider RC Checklist ==="
    echo "Status: SKIPPED"
    echo "Reason: $local_reason"
    echo ""
    echo "Environment Gates:"
    echo "  CORTEX_ENABLE_REAL_PROVIDERS: $GATE_1"
    echo "  CORTEX_ENABLE_REAL_EXECUTION: $GATE_2"
    echo "  CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD: $GATE_3"
    echo ""
    echo "To run live checks explicitly:"
    echo "  export CORTEX_ENABLE_REAL_PROVIDERS=true"
    echo "  export CORTEX_ENABLE_REAL_EXECUTION=true"
    echo "  export CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true"
    echo "  ./scripts/live-provider-rc-checklist.sh --run-live"
    echo ""
    echo "=== Result: SKIPPED ==="
  fi
  exit 0
fi

if [[ "$JSON_OUTPUT" != "true" ]]; then
  echo "=== Live Provider RC Checklist (RUNNING LIVE) ==="
  echo "Timeout per script: ${PROVIDER_TIMEOUT}s"
  echo ""
fi

live_scripts=(
  "scripts/live-provider-dogfood.sh"
  "scripts/live-partner-workflow-dogfood.sh"
  "scripts/native-loop-live-proof.sh"
)

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

for live_script in "${live_scripts[@]}"; do
  if [[ ! -f "$live_script" ]]; then
    skip "$live_script not present"
    continue
  fi

  if [[ ! -x "$live_script" ]]; then
    skip "$live_script not executable"
    continue
  fi

  out_file="$TMP_DIR/$(basename "$live_script").log"
  rc=0
  if run_script_with_timeout "$live_script" "$PROVIDER_TIMEOUT" "$out_file"; then
    pass "$live_script"
    continue
  else
    rc=$?
  fi

  if [[ "$rc" -eq 124 ]]; then
    timeout_fail "$live_script"
    continue
  fi

  if rg -qi 'auth|unauthorized|forbidden|invalid[_ -]?key|api[_ -]?key|token' "$out_file"; then
    auth_fail "$live_script"
  else
    fail "$live_script"
  fi

  if [[ "$JSON_OUTPUT" != "true" ]]; then
    echo "    redacted_error_preview:"
    tail -n 5 "$out_file" | redact_secrets | sed 's/^/      /'
  fi
done

FINAL_STATUS="pass"
if [[ "$FAIL" -gt 0 ]]; then
  FINAL_STATUS="fail"
fi
if [[ "$TIMEOUT_COUNT" -gt 0 ]]; then
  FINAL_STATUS="timeout"
fi
if [[ "$PASS" -eq 0 && "$SKIP" -gt 0 && "$FAIL" -eq 0 && "$TIMEOUT_COUNT" -eq 0 && "$AUTH_FAIL" -eq 0 ]]; then
  FINAL_STATUS="skipped"
fi

if [[ "$JSON_OUTPUT" == "true" ]]; then
  cat <<JSON
{
  "status": "$FINAL_STATUS",
  "summary": {
    "passed": $PASS,
    "failed": $FAIL,
    "skipped": $SKIP,
    "timeout": $TIMEOUT_COUNT,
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
    "requires_run_live_flag": true,
    "scripts": [
      "scripts/live-provider-dogfood.sh",
      "scripts/live-partner-workflow-dogfood.sh",
      "scripts/native-loop-live-proof.sh"
    ]
  },
  "providers_not_called": false,
  "exit_code": $([ "$FAIL" -eq 0 ] && [ "$TIMEOUT_COUNT" -eq 0 ] && [ "$AUTH_FAIL" -eq 0 ] && echo '0' || echo '1')
}
JSON
else
  echo ""
  echo "=== Live Provider RC Checklist Results ==="
  echo "Passed: $PASS"
  echo "Failed: $FAIL"
  echo "Skipped: $SKIP"
  echo "Timeout: $TIMEOUT_COUNT"
  echo "Auth Failures: $AUTH_FAIL"
  if [[ "$FAIL" -eq 0 && "$TIMEOUT_COUNT" -eq 0 && "$AUTH_FAIL" -eq 0 ]]; then
    echo "live_provider_rc_checklist: PASS"
  else
    echo "live_provider_rc_checklist: FAIL"
  fi
fi

if [[ "$FAIL" -eq 0 && "$TIMEOUT_COUNT" -eq 0 && "$AUTH_FAIL" -eq 0 ]]; then
  exit 0
fi
exit 1
