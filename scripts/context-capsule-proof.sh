#!/usr/bin/env bash
set -euo pipefail

PASS=0
FAIL=0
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

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }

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

SECRET_RE='SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}'
PROOF_STATUS=FAIL

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

echo "=== Context Capsule Proof ==="
echo "$BIN_MODE"

OUT=""
if OUT=$("${BIN[@]}" context pack --workflow diff_triage --max-tokens 2500 --project-id default --json 2>&1); then
  if printf '%s\n' "$OUT" | valid_json; then
    pass "context pack JSON parses"
  else
    printf '%s\n' "$OUT"
    fail "context pack JSON parses"
  fi

  if json_assert "$OUT" "pack = payload['context_pack']; assert payload['ok'] is True; assert pack['pack_id'].startswith('ctxpack_'); assert pack['workflow_id'] == 'diff_triage'; assert pack['selected_capsules']; assert 'budget_decision' in pack; assert pack['trace']['trace_id'].startswith('ctxtrace_')"; then
    pass "context pack shape"
  else
    fail "context pack shape"
  fi

  if json_assert "$OUT" "pack = payload['context_pack']; capsule = pack['selected_capsules'][0]['capsule']; assert capsule['capsule_id'].startswith('cap_'); assert capsule['source_uri']; assert capsule['content_hash']; assert capsule['token_estimate'] > 0; assert capsule['safety']['read_only'] is True; assert capsule['safety']['secret_scanned'] is True; assert capsule['safety']['raw_output_stored'] is False; assert pack['trace']['tokens_sent'] == pack['compact_tokens_sent']; assert pack['raw_tokens_avoided'] >= 0"; then
    pass "capsule contract fields"
  else
    fail "capsule contract fields"
  fi

  if printf '%s\n' "$OUT" | grep -Eq "$SECRET_RE"; then
    fail "context pack output contains secret-like marker"
  else
    pass "context pack output has no secret-like marker"
  fi
else
  printf '%s\n' "$OUT"
  fail "context pack command"
fi

if [[ "$FAIL" -eq 0 ]]; then
  PROOF_STATUS=PASS
fi

echo "context_capsule_proof: $PROOF_STATUS"
echo "passes: $PASS"
echo "failures: $FAIL"

if [[ "$FAIL" -ne 0 ]]; then
  exit 1
fi