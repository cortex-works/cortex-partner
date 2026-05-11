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
SELF_TEST=false
UNKNOWN_OPTION=""

PROVIDER_TIMEOUT=180
TIMEOUT_MODE=""

live_scripts=(
  "scripts/live-provider-dogfood.sh"
  "scripts/live-partner-workflow-dogfood.sh"
  "scripts/native-loop-live-proof.sh"
)

for arg in "$@"; do
  if [[ "$arg" == "--json" ]]; then
    JSON_OUTPUT=true
    break
  fi
done

while [[ $# -gt 0 ]]; do
  case "$1" in
    --run-live) RUN_LIVE=true; shift ;;
    --json) JSON_OUTPUT=true; shift ;;
    --self-test) SELF_TEST=true; shift ;;
    *) UNKNOWN_OPTION="$1"; break ;;
  esac
done

if [[ -n "$UNKNOWN_OPTION" ]]; then
  if [[ "$JSON_OUTPUT" == "true" ]]; then
    cat <<JSON
{
  "status": "error",
  "reason": "unknown option: $UNKNOWN_OPTION",
  "live_scripts_available": 0,
  "live_scripts_attempted": 0,
  "live_scripts_skipped": 0,
  "providers_tested": false,
  "providers_not_called": true,
  "exit_code": 2
}
JSON
  else
    echo "ERROR: unknown option: $UNKNOWN_OPTION"
  fi
  exit 2
fi

count_live_scripts_available() {
  local count=0
  local live_script
  for live_script in "${live_scripts[@]}"; do
    if [[ -f "$live_script" && -x "$live_script" ]]; then
      count=$((count + 1))
    fi
  done
  echo "$count"
}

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

resolve_timeout_mode() {
  if [[ -f "scripts/run-with-timeout.py" ]] && command -v python3 >/dev/null 2>&1; then
    TIMEOUT_MODE="run_with_timeout_py"
    return 0
  fi
  if command -v timeout >/dev/null 2>&1; then
    TIMEOUT_MODE="timeout"
    return 0
  fi
  if command -v gtimeout >/dev/null 2>&1; then
    TIMEOUT_MODE="gtimeout"
    return 0
  fi
  if command -v python3 >/dev/null 2>&1; then
    TIMEOUT_MODE="python_inline"
    return 0
  fi
  return 1
}

run_with_timeout_capture() {
  local timeout_secs="$1"
  local output_file="$2"
  shift 2

  case "$TIMEOUT_MODE" in
    run_with_timeout_py)
      python3 scripts/run-with-timeout.py --timeout "$timeout_secs" --log "$output_file" -- "$@"
      return $?
      ;;
    timeout)
      timeout "$timeout_secs" "$@" >"$output_file" 2>&1
      return $?
      ;;
    gtimeout)
      gtimeout "$timeout_secs" "$@" >"$output_file" 2>&1
      return $?
      ;;
    python_inline)
      python3 - "$timeout_secs" "$output_file" "$@" <<'PYEOF'
import subprocess
import sys

timeout_secs = int(sys.argv[1])
out_path = sys.argv[2]
cmd = sys.argv[3:]

try:
    completed = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_secs)
    with open(out_path, "w", encoding="utf-8") as f:
      f.write(completed.stdout)
      f.write(completed.stderr)
    raise SystemExit(completed.returncode)
except subprocess.TimeoutExpired as exc:
    with open(out_path, "w", encoding="utf-8") as f:
      if exc.stdout:
        f.write(exc.stdout if isinstance(exc.stdout, str) else exc.stdout.decode("utf-8", "replace"))
      if exc.stderr:
        f.write(exc.stderr if isinstance(exc.stderr, str) else exc.stderr.decode("utf-8", "replace"))
      f.write(f"\nTimed out after {timeout_secs}s\n")
    raise SystemExit(124)
PYEOF
      return $?
      ;;
    *)
      echo "ERROR: timeout mode is not initialized" >&2
      return 2
      ;;
  esac
}

run_self_test() {
  local tmp_dir out_file json_out invalid_log invalid_json_log rc
  tmp_dir=$(mktemp -d)
  trap 'rm -rf "$tmp_dir"' EXIT

  echo "=== Live Provider RC Checklist Self-Test ==="

  if resolve_timeout_mode; then
    pass "timeout resolver selected mode: $TIMEOUT_MODE"
  else
    fail "timeout resolver found no supported timeout mechanism"
    echo "=== Self-Test: $PASS passed, $FAIL failed ==="
    echo "live_provider_rc_checklist: SELF-TEST FAIL"
    exit 1
  fi

  out_file="$tmp_dir/sleep0.log"
  if run_with_timeout_capture 2 "$out_file" sleep 0; then
    pass "timeout runner executes sleep 0 successfully"
  else
    fail "timeout runner executes sleep 0 successfully"
  fi

  out_file="$tmp_dir/sleep_timeout.log"
  rc=0
  if run_with_timeout_capture 1 "$out_file" sleep 2; then
    fail "timeout runner enforces timeout on long sleep"
  else
    rc=$?
    if [[ "$rc" -eq 124 ]]; then
      pass "timeout runner enforces timeout on long sleep"
    else
      fail "timeout runner enforces timeout on long sleep"
    fi
  fi

  json_out=$(CORTEX_ENABLE_REAL_PROVIDERS=false CORTEX_ENABLE_REAL_EXECUTION=false CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=false "$0" --json)
  if echo "$json_out" | rg -q '"status": "skipped"'; then
    pass "default skip JSON reports status skipped"
  else
    fail "default skip JSON reports status skipped"
  fi

  if echo "$json_out" | rg -q '"providers_not_called": true'; then
    pass "default skip JSON reports providers_not_called=true"
  else
    fail "default skip JSON reports providers_not_called=true"
  fi

  if echo "$json_out" | rg -q '"providers_tested": false'; then
    pass "default skip JSON reports providers_tested=false"
  else
    fail "default skip JSON reports providers_tested=false"
  fi

  invalid_log="$tmp_dir/invalid-option.log"
  set +e
  "$0" --definitely-invalid-option >"$invalid_log" 2>&1
  rc=$?
  set -e
  if [[ "$rc" -eq 2 ]] && rg -q '^ERROR: unknown option: --definitely-invalid-option$' "$invalid_log"; then
    pass "invalid option fails fast in text mode with exit 2"
  else
    fail "invalid option fails fast in text mode with exit 2"
  fi

  invalid_json_log="$tmp_dir/invalid-option.json"
  set +e
  "$0" --json --definitely-invalid-option >"$invalid_json_log" 2>&1
  rc=$?
  set -e
  if [[ "$rc" -eq 2 ]] && rg -q '"providers_not_called": true' "$invalid_json_log" && rg -q '"status": "error"' "$invalid_json_log"; then
    pass "invalid option fails fast in JSON mode with providers_not_called=true"
  else
    fail "invalid option fails fast in JSON mode with providers_not_called=true"
  fi

  echo ""
  echo "=== Self-Test: $PASS passed, $FAIL failed ==="
  if [[ "$FAIL" -eq 0 ]]; then
    echo "live_provider_rc_checklist: SELF-TEST PASS"
    exit 0
  fi
  echo "live_provider_rc_checklist: SELF-TEST FAIL"
  exit 1
}

if [[ "$SELF_TEST" == "true" ]]; then
  run_self_test
fi

GATE_1="${CORTEX_ENABLE_REAL_PROVIDERS:-false}"
GATE_2="${CORTEX_ENABLE_REAL_EXECUTION:-false}"
GATE_3="${CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD:-false}"

if [[ "$GATE_1" != "true" ]] || [[ "$GATE_2" != "true" ]] || [[ "$GATE_3" != "true" ]] || [[ "$RUN_LIVE" != "true" ]]; then
  LIVE_AVAILABLE=$(count_live_scripts_available)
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
  "live_scripts_available": $LIVE_AVAILABLE,
  "live_scripts_attempted": 0,
  "live_scripts_skipped": 0,
  "providers_tested": false,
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

if ! resolve_timeout_mode; then
  LIVE_AVAILABLE=$(count_live_scripts_available)
  if [[ "$JSON_OUTPUT" == "true" ]]; then
    cat <<JSON
{
  "status": "error",
  "reason": "no portable timeout mechanism available (requires scripts/run-with-timeout.py, timeout, gtimeout, or python3)",
  "live_scripts_available": $LIVE_AVAILABLE,
  "live_scripts_attempted": 0,
  "live_scripts_skipped": 0,
  "providers_tested": false,
  "providers_not_called": true,
  "exit_code": 1
}
JSON
  else
    echo "ERROR: no portable timeout mechanism available."
    echo "Requires one of: scripts/run-with-timeout.py + python3, timeout, gtimeout, or python3 inline fallback."
    echo "Providers were not called."
  fi
  exit 1
fi

if [[ "$JSON_OUTPUT" != "true" ]]; then
  echo "=== Live Provider RC Checklist (RUNNING LIVE) ==="
  echo "Timeout mode: $TIMEOUT_MODE"
  echo "Timeout per script: ${PROVIDER_TIMEOUT}s"
  echo ""
fi

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

LIVE_AVAILABLE=0
LIVE_ATTEMPTED=0
LIVE_SKIPPED=0

for live_script in "${live_scripts[@]}"; do
  if [[ ! -f "$live_script" ]]; then
    skip "$live_script not present"
    continue
  fi

  if [[ ! -x "$live_script" ]]; then
    skip "$live_script not executable"
    continue
  fi

  LIVE_AVAILABLE=$((LIVE_AVAILABLE + 1))

  out_file="$TMP_DIR/$(basename "$live_script").log"
  LIVE_ATTEMPTED=$((LIVE_ATTEMPTED + 1))
  rc=0
  if run_with_timeout_capture "$PROVIDER_TIMEOUT" "$out_file" bash "$live_script"; then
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

LIVE_SKIPPED=$SKIP
PROVIDERS_TESTED=false
PROVIDERS_NOT_CALLED=true
if [[ "$LIVE_ATTEMPTED" -gt 0 ]]; then
  PROVIDERS_TESTED=true
  PROVIDERS_NOT_CALLED=false
fi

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
  "live_scripts_available": $LIVE_AVAILABLE,
  "live_scripts_attempted": $LIVE_ATTEMPTED,
  "live_scripts_skipped": $LIVE_SKIPPED,
  "providers_tested": $PROVIDERS_TESTED,
  "environment_gates": {
    "cortex_enable_real_providers": true,
    "cortex_enable_real_execution": true,
    "cortex_enable_live_provider_dogfood": true
  },
  "test_config": {
    "provider_timeout_seconds": $PROVIDER_TIMEOUT,
    "timeout_mode": "$TIMEOUT_MODE",
    "requires_run_live_flag": true,
    "scripts": [
      "scripts/live-provider-dogfood.sh",
      "scripts/live-partner-workflow-dogfood.sh",
      "scripts/native-loop-live-proof.sh"
    ]
  },
  "providers_not_called": $PROVIDERS_NOT_CALLED,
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
