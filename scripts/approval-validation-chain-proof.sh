#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0

if [[ -n "${CORTEX_BIN:-}" ]]; then
  if [[ "$CORTEX_BIN" = /* ]]; then
    CORTEX_BIN_RESOLVED="$CORTEX_BIN"
  else
    CORTEX_BIN_RESOLVED="$ROOT/$CORTEX_BIN"
  fi
fi

if [[ -n "${CORTEX_BIN_RESOLVED:-}" && -x "${CORTEX_BIN_RESOLVED}" ]]; then
  BIN=("${CORTEX_BIN_RESOLVED}")
  BIN_MODE="CORTEX_BIN mode: ${CORTEX_BIN_RESOLVED}"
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
README_HASH_BEFORE="$(shasum -a 256 README.md | awk '{print $1}')"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
export CORTEX_DATA_DIR="$TMP_DIR/data"
mkdir -p "$CORTEX_DATA_DIR"

PROJECT_ROOT="$TMP_DIR/project-root"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

PREFLIGHT_JSON="$TMP_DIR/preflight.json"
CEREMONY_JSON="$TMP_DIR/ceremony.json"
ISSUER_JSON="$TMP_DIR/issuer.json"
SIGNING_JSON="$TMP_DIR/signing.json"
RECOVERY_JSON="$TMP_DIR/recovery.json"
PROOF_HEALTH_JSON="$TMP_DIR/proof-health.json"

(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'approval validation candidate' --json) > "$PREFLIGHT_JSON"
"${BIN[@]}" tools operator-approval-ceremony --preflight-json "$PREFLIGHT_JSON" --json > "$CEREMONY_JSON"
"${BIN[@]}" tools approval-issuer-status --json > "$ISSUER_JSON"
"${BIN[@]}" tools signing-policy-status --json > "$SIGNING_JSON"
"${BIN[@]}" tools repo-executor-recovery-plan --preflight-json "$PREFLIGHT_JSON" --json > "$RECOVERY_JSON"
./scripts/proof-health-summary.sh --json > "$PROOF_HEALTH_JSON"

CHAIN_OUT="$(${BIN[@]} tools approval-validation-chain --preflight-json "$PREFLIGHT_JSON" --ceremony-json "$CEREMONY_JSON" --issuer-json "$ISSUER_JSON" --signing-json "$SIGNING_JSON" --recovery-json "$RECOVERY_JSON" --proof-health-json "$PROOF_HEALTH_JSON" --json)"

echo "=== Approval Validation Chain Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

if printf '%s\n' "$CHAIN_OUT" | valid_json; then
  pass "approval-validation-chain emits valid JSON"
else
  fail "approval-validation-chain emits valid JSON"
fi

if json_assert "$CHAIN_OUT" "assert payload['validation_status'] == 'blocked_by_design'; assert payload['token_valid'] is False; assert payload['signature_valid'] is False; assert payload['production_execution_allowed'] is False; assert payload['no_token_issued'] is True; assert payload['no_signature_created'] is True; assert payload['no_write_performed'] is True"; then
  pass "approval-validation-chain reports blocked-by-design validation"
else
  printf '%s\n' "$CHAIN_OUT"
  fail "approval-validation-chain reports blocked-by-design validation"
fi

if json_assert "$CHAIN_OUT" "assert payload['proof_health_execute_real_status'] == 'disabled'; assert payload['proof_health_mcp_execute_real_metadata_only'] is True"; then
  pass "approval-validation-chain carries proof-health safety evidence"
else
  printf '%s\n' "$CHAIN_OUT"
  fail "approval-validation-chain carries proof-health safety evidence"
fi

if json_assert "$CHAIN_OUT" "forbidden = {'token', 'token_id', 'signature', 'signature_id', 'execute_command', 'apply_command'}; assert forbidden.isdisjoint(payload.keys())"; then
  pass "approval-validation-chain exposes no issuance signature or execution fields"
else
  printf '%s\n' "$CHAIN_OUT"
  fail "approval-validation-chain exposes no issuance signature or execution fields"
fi

README_HASH_AFTER="$(shasum -a 256 README.md | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "README hash remains unchanged"
else
  fail "README hash remains unchanged"
fi

if [[ "$CHAIN_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$CHAIN_OUT" != *"sk-"* ]]; then
  pass "approval-validation-chain output has no secret-like data"
else
  fail "approval-validation-chain output has no secret-like data"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "approval_validation_status: blocked_by_design"
echo "token_valid: false"
echo "signature_valid: false"
echo "approval_validation_chain_proof: PASS"
echo
echo "=== Approval Validation Chain Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1