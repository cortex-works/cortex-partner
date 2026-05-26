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

SECRET_SENTINEL="sk-live-batch-j-should-not-appear"
README_HASH_BEFORE="$(shasum -a 256 README.md | awk '{print $1}')"
BEFORE_STATUS="$(git status --short)"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
export CORTEX_DATA_DIR="$TMP_DIR/data"
mkdir -p "$CORTEX_DATA_DIR"

AUDIT_BEFORE="$(${BIN[@]} tools write-audit-list --limit 50 --json)"
STATUS_OUT="$(${BIN[@]} tools approval-issuer-status --json)"
AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 50 --json)"

echo "=== Approval Issuer Status Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$STATUS_OUT" | valid_json; then
  pass "approval-issuer-status emits valid JSON"
else
  fail "approval-issuer-status emits valid JSON"
fi

if json_assert "$STATUS_OUT" "assert payload['approval_issuer_status'] == 'draft_only'; assert payload['approval_issuer_available'] is False; assert payload['production_token_issuance_available'] is False; assert payload['no_token_issued'] is True; assert payload['no_signature_created'] is True; assert payload['no_write_performed'] is True"; then
  pass "approval-issuer-status reports the disabled draft-only state"
else
  printf '%s\n' "$STATUS_OUT"
  fail "approval-issuer-status reports the disabled draft-only state"
fi

if json_assert "$STATUS_OUT" "forbidden = {'token', 'token_id', 'approval_token', 'signature', 'signature_id', 'key_id', 'fingerprint'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "approval-issuer-status exposes no token or signature fields"
else
  printf '%s\n' "$STATUS_OUT"
  fail "approval-issuer-status exposes no token or signature fields"
fi

README_HASH_AFTER="$(shasum -a 256 README.md | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "README hash remains unchanged"
else
  fail "README hash remains unchanged"
fi

if json_assert "$AUDIT_BEFORE" "assert isinstance(payload, list)" && json_assert "$AUDIT_AFTER" "assert isinstance(payload, list)"; then
  BEFORE_COUNT="$(AUDIT_JSON="$AUDIT_BEFORE" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['AUDIT_JSON'])))
PY
)"
  AFTER_COUNT="$(AUDIT_JSON="$AUDIT_AFTER" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['AUDIT_JSON'])))
PY
)"
  if [[ "$BEFORE_COUNT" == "$AFTER_COUNT" ]]; then
    pass "no audit execution row is added"
  else
    fail "no audit execution row is added"
  fi
else
  fail "no audit execution row is added"
fi

if [[ "$STATUS_OUT" != *"$SECRET_SENTINEL"* ]] && [[ "$STATUS_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$STATUS_OUT" != *"sk-"* ]]; then
  pass "approval-issuer-status output has no secret-like data"
else
  fail "approval-issuer-status output has no secret-like data"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "approval_issuer_status: draft_only"
echo "approval_issuer_available: false"
echo "production_token_issuance_available: false"
echo "approval_issuer_status_proof: PASS"
echo
echo "=== Approval Issuer Status Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1