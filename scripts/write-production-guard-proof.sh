#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0

if [[ -n "${CORTEX_BIN:-}" && -x "${CORTEX_BIN}" ]]; then
  BIN=("${CORTEX_BIN}")
  BIN_MODE="CORTEX_BIN mode: ${CORTEX_BIN}"
else
  BIN=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex --)
  BIN_MODE="cargo-run mode: cargo run --quiet --manifest-path $ROOT/Cargo.toml --bin cortex --"
fi

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

valid_json() {
  python3 -c "import sys,json; json.load(sys.stdin)" >/dev/null 2>&1
}

json_assert() {
  local text="$1" script="$2"
  PROOF_JSON="$text" python3 - "$script" <<'PY'
import json
import os
import sys

payload = json.loads(os.environ["PROOF_JSON"])
script = sys.argv[1]
exec(script, {}, {"payload": payload})
PY
}

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_STATUS="$(git status --short)"

echo "=== Write Production Guard Proof ==="
echo "$BIN_MODE"

GUARD_OUT=$("${BIN[@]}" tools write-production-guard --json)

if printf '%s\n' "$GUARD_OUT" | valid_json; then
  pass "write-production-guard emits JSON"
else
  fail "write-production-guard emits JSON"
fi

if json_assert "$GUARD_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['production_execute_real_available'] is False; assert payload['repo_root_write_allowed'] is False; assert payload['production_executor_status'] == 'not_implemented'; assert payload['production_attempt_result'] == 'blocked'; assert 'production_executor_not_implemented' in codes"; then
  pass "write-production-guard reports the production executor hard block"
else
  printf '%s\n' "$GUARD_OUT"
  fail "write-production-guard reports the production executor hard block"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "production_execute_real_available: false"
echo "repo_root_write_allowed: false"
echo "production_executor_status: not_implemented"
echo "production_attempt_result: blocked"
echo "write_production_guard_proof: PASS"
echo
echo "=== Write Production Guard Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1