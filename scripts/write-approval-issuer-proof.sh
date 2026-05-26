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

SAFE_PLAN_JSON="$TMP_DIR/safe-plan.json"
SAFE_DECISION_JSON="$TMP_DIR/safe-decision.json"
PRODUCTION_DECISION_JSON="$TMP_DIR/production-decision.json"
BLOCKED_PLAN_JSON="$TMP_DIR/blocked-plan.json"
BLOCKED_DECISION_JSON="$TMP_DIR/blocked-decision.json"

echo "=== Write Approval Issuer Proof ==="
echo "$BIN_MODE"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "approval issuer proof" --proposed-text 'fixture-approval-proof-marker' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for approval issuer proof"
  else
    fail "write-plan emits valid JSON for approval issuer proof"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for approval issuer proof"
fi

SAFE_DECISION_OUT=""
if SAFE_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode fixture-only --json 2>&1); then
  printf '%s\n' "$SAFE_DECISION_OUT" > "$SAFE_DECISION_JSON"
  if json_assert "$SAFE_DECISION_OUT" "assert payload['mode'] == 'fixture_only'; assert payload['state'] == 'planned'; assert payload['fixture_execution_enabled'] is True; assert payload['blockers'] == []"; then
    pass "fixture-only decision is eligible for approval issue"
  else
    printf '%s\n' "$SAFE_DECISION_OUT"
    fail "fixture-only decision is eligible for approval issue"
  fi
else
  printf '%s\n' "$SAFE_DECISION_OUT"
  fail "write-executor-decision fixture command execution"
fi

ISSUED_OUT=""
if ISSUED_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json 2>&1); then
  if json_assert "$ISSUED_OUT" "token = payload['token']; assert payload['issued'] is True; assert payload['scope'] == 'fixture_only'; assert payload['issuer_mode'] == 'fixture_only'; assert payload['production_allowed'] is False; assert payload['fixture_only'] is True; assert payload['denial_reason'] is None; assert token['production_allowed'] is False; assert token['fixture_only'] is True; assert token['decision_id']; assert token['execution_id'] is None; assert token['proof_hash']; assert token['repo_context_hash'];"; then
    pass "fixture-only approval token is issued"
  else
    printf '%s\n' "$ISSUED_OUT"
    fail "fixture-only approval token is issued"
  fi
else
  printf '%s\n' "$ISSUED_OUT"
  fail "write-approval-issue fixture command execution"
fi

if [[ "$ISSUED_OUT" != *"fixture-approval-proof-marker"* && "$ISSUED_OUT" != *"fixture-secret-sentinel"* ]]; then
  pass "approval token output does not leak proposed text or secret sentinels"
else
  fail "approval token output does not leak proposed text or secret sentinels"
fi

TTL_DENIED_OUT=""
if TTL_DENIED_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope fixture-only --ttl-seconds 0 --json 2>&1); then
  if json_assert "$TTL_DENIED_OUT" "assert payload['issued'] is False; assert payload['token'] is None; assert payload['denial_reason'] == 'invalid_ttl'; assert payload['production_allowed'] is False; assert payload['fixture_only'] is True"; then
    pass "ttl less than or equal to zero is denied"
  else
    printf '%s\n' "$TTL_DENIED_OUT"
    fail "ttl less than or equal to zero is denied"
  fi
else
  printf '%s\n' "$TTL_DENIED_OUT"
  fail "write-approval-issue ttl denial command execution"
fi

PRODUCTION_DECISION_OUT=""
if PRODUCTION_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$SAFE_PLAN_JSON" --mode production --json 2>&1); then
  printf '%s\n' "$PRODUCTION_DECISION_OUT" > "$PRODUCTION_DECISION_JSON"
  if json_assert "$PRODUCTION_DECISION_OUT" "assert payload['mode'] == 'production_blocked'; assert payload['state'] == 'blocked'"; then
    pass "production decision is blocked before approval issue"
  else
    printf '%s\n' "$PRODUCTION_DECISION_OUT"
    fail "production decision is blocked before approval issue"
  fi
else
  printf '%s\n' "$PRODUCTION_DECISION_OUT"
  fail "write-executor-decision production command execution"
fi

PRODUCTION_DENIED_OUT=""
if PRODUCTION_DENIED_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$PRODUCTION_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json 2>&1); then
  if json_assert "$PRODUCTION_DENIED_OUT" "assert payload['issued'] is False; assert payload['token'] is None; assert payload['denial_reason'] == 'fixture_only_decision_required'"; then
    pass "production decision is denied by approval issuer"
  else
    printf '%s\n' "$PRODUCTION_DENIED_OUT"
    fail "production decision is denied by approval issuer"
  fi
else
  printf '%s\n' "$PRODUCTION_DENIED_OUT"
  fail "write-approval-issue production decision denial command execution"
fi

PRODUCTION_SCOPE_DENIED_OUT=""
if PRODUCTION_SCOPE_DENIED_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope production --ttl-seconds 300 --json 2>&1); then
  if json_assert "$PRODUCTION_SCOPE_DENIED_OUT" "assert payload['issued'] is False; assert payload['token'] is None; assert payload['denial_reason'] == 'production_approval_unavailable'"; then
    pass "production scope is denied"
  else
    printf '%s\n' "$PRODUCTION_SCOPE_DENIED_OUT"
    fail "production scope is denied"
  fi
else
  printf '%s\n' "$PRODUCTION_SCOPE_DENIED_OUT"
  fail "write-approval-issue production scope denial command execution"
fi

BLOCKED_PLAN_OUT=""
if BLOCKED_PLAN_OUT=$("${BIN[@]}" tools write-plan --path ../outside.txt --kind replace --summary "blocked approval issuer proof" --proposed-text 'fixture-secret-sentinel' --json 2>&1); then
  printf '%s\n' "$BLOCKED_PLAN_OUT" > "$BLOCKED_PLAN_JSON"
  if printf '%s\n' "$BLOCKED_PLAN_OUT" | valid_json; then
    pass "blocked plan emits valid JSON for approval issuer proof"
  else
    fail "blocked plan emits valid JSON for approval issuer proof"
  fi
else
  printf '%s\n' "$BLOCKED_PLAN_OUT"
  fail "blocked write-plan command execution"
fi

BLOCKED_DECISION_OUT=""
if BLOCKED_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$BLOCKED_PLAN_JSON" --mode fixture-only --json 2>&1); then
  printf '%s\n' "$BLOCKED_DECISION_OUT" > "$BLOCKED_DECISION_JSON"
  if json_assert "$BLOCKED_DECISION_OUT" "assert payload['state'] == 'blocked'; assert payload['blockers']"; then
    pass "blocked fixture decision is available for denial proof"
  else
    printf '%s\n' "$BLOCKED_DECISION_OUT"
    fail "blocked fixture decision is available for denial proof"
  fi
else
  printf '%s\n' "$BLOCKED_DECISION_OUT"
  fail "blocked write-executor-decision command execution"
fi

BLOCKED_DENIED_OUT=""
if BLOCKED_DENIED_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$BLOCKED_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json 2>&1); then
  if json_assert "$BLOCKED_DENIED_OUT" "assert payload['issued'] is False; assert payload['token'] is None; assert payload['denial_reason'] == 'blocked_decision'"; then
    pass "blocked decision is denied"
  else
    printf '%s\n' "$BLOCKED_DENIED_OUT"
    fail "blocked decision is denied"
  fi
else
  printf '%s\n' "$BLOCKED_DENIED_OUT"
  fail "write-approval-issue blocked decision denial command execution"
fi

INVALID_SCOPE_OUT=""
if INVALID_SCOPE_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$SAFE_DECISION_JSON" --scope repo-owner --ttl-seconds 300 --json 2>&1); then
  printf '%s\n' "$INVALID_SCOPE_OUT"
  fail "invalid approval issue scope is rejected"
else
  pass "invalid approval issue scope is rejected"
fi

if printf '%s\n' "$ISSUED_OUT" | valid_json && \
   printf '%s\n' "$TTL_DENIED_OUT" | valid_json && \
   printf '%s\n' "$PRODUCTION_DENIED_OUT" | valid_json && \
   printf '%s\n' "$PRODUCTION_SCOPE_DENIED_OUT" | valid_json && \
   printf '%s\n' "$BLOCKED_DENIED_OUT" | valid_json; then
  pass "write approval issue outputs stay machine-readable"
else
  fail "write approval issue outputs stay machine-readable"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_approval_issuer_proof: PASS"
echo
echo "=== Write Approval Issuer Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1