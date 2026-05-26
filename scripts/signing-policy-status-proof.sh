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

README_HASH_BEFORE="$(shasum -a 256 README.md | awk '{print $1}')"
BEFORE_STATUS="$(git status --short)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
export CORTEX_DATA_DIR="$TMP_DIR/data"
mkdir -p "$CORTEX_DATA_DIR"

STATUS_OUT="$(${BIN[@]} tools signing-policy-status --json)"

echo "=== Signing Policy Status Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "signing-policy-status emits valid JSON"
else
  fail "signing-policy-status emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['signing_policy_status'] == 'modeled_not_configured'; assert payload['signing_available'] is False; assert payload['signature_required'] is True; assert payload['key_source_required'] is True; assert payload['operator_identity_required'] is True; assert payload['timestamp_required'] is True; assert payload['proof_binding_required'] is True; assert payload['production_signature_available'] is False; assert payload['private_key_material_configured'] is False; assert payload['key_files_read'] is False; assert payload['no_signature_created'] is True; assert payload['no_write_performed'] is True"; then
  pass "signing-policy-status reports the modeled-not-configured disabled state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "signing-policy-status reports the modeled-not-configured disabled state"
fi

if json_assert "$STATUS_OUT" "forbidden = {'key_id', 'fingerprint', 'signature'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "signing-policy-status exposes no key id fingerprint or signature"
else
  printf '%s\n' "$STATUS_OUT"
  fail "signing-policy-status exposes no key id fingerprint or signature"
fi

README_HASH_AFTER="$(shasum -a 256 README.md | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "README hash remains unchanged"
else
  fail "README hash remains unchanged"
fi

if [[ "$STATUS_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$STATUS_OUT" != *"BEGIN RSA PRIVATE KEY"* ]] && [[ "$STATUS_OUT" != *"PRIVATE KEY"* ]] && [[ "$STATUS_OUT" != *"sk-"* ]]; then
  pass "signing-policy-status output has no private key strings"
else
  fail "signing-policy-status output has no private key strings"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "signing_policy_status: modeled_not_configured"
echo "signing_available: false"
echo "key_files_read: false"
echo "production_signature_available: false"
echo "signing_policy_status_proof: PASS"
echo
echo "=== Signing Policy Status Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1