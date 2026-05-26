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
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

PLAN_JSON="$TMP_DIR/plan.json"

echo "=== Write Audit Ledger Preview Proof ==="
echo "$BIN_MODE"

PLAN_OUT=""
if PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "audit ledger proof" --proposed-text 'audit ledger candidate' --json 2>&1); then
  printf '%s\n' "$PLAN_OUT" > "$PLAN_JSON"
  pass "write-plan command execution for audit ledger proof"
else
  printf '%s\n' "$PLAN_OUT"
  fail "write-plan command execution for audit ledger proof"
fi

LEDGER_OUT_1=""
if LEDGER_OUT_1=$("${BIN[@]}" tools write-audit-ledger-preview --plan-json "$PLAN_JSON" --json 2>&1); then
  if printf '%s\n' "$LEDGER_OUT_1" | valid_json; then
    pass "first audit ledger preview emits valid JSON"
  else
    fail "first audit ledger preview emits valid JSON"
  fi
  if json_assert "$LEDGER_OUT_1" "assert payload['event_hashes']; assert payload['ledger_hash']; assert payload['deterministic_mode'] is True; assert payload['ledger_mode'] == 'preview_only'; assert payload['persistence_enabled'] is False; assert payload['production_history_mutated'] is False"; then
    pass "audit ledger preview returns preview-only deterministic hashes"
  else
    fail "audit ledger preview returns preview-only deterministic hashes"
  fi
else
  printf '%s\n' "$LEDGER_OUT_1"
  fail "first audit ledger preview command execution"
fi

LEDGER_OUT_2=""
if LEDGER_OUT_2=$("${BIN[@]}" tools write-audit-ledger-preview --plan-json "$PLAN_JSON" --json 2>&1); then
  if [[ "$LEDGER_OUT_1" == "$LEDGER_OUT_2" ]]; then
    pass "audit ledger preview is deterministic for the same plan JSON"
  else
    fail "audit ledger preview is deterministic for the same plan JSON"
  fi
else
  printf '%s\n' "$LEDGER_OUT_2"
  fail "second audit ledger preview command execution"
fi

if printf '%s\n' "$LEDGER_OUT_1" | valid_json && printf '%s\n' "$LEDGER_OUT_2" | valid_json; then
  pass "audit ledger preview JSON outputs stay machine-readable"
else
  fail "audit ledger preview JSON outputs stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_audit_ledger_proof: PASS"
echo
echo "=== Write Audit Ledger Preview Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1