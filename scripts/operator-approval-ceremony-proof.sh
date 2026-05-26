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

README_HASH_BEFORE="$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')"
PREFLIGHT_JSON="$TMP_DIR/preflight.json"

echo "=== Operator Approval Ceremony Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

PREFLIGHT_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'operator approval candidate' --json)
printf '%s\n' "$PREFLIGHT_OUT" > "$PREFLIGHT_JSON"

CEREMONY_OUT=$("${BIN[@]}" tools operator-approval-ceremony --preflight-json "$PREFLIGHT_JSON" --json)

if printf '%s\n' "$CEREMONY_OUT" | valid_json; then
  pass "operator approval ceremony emits valid JSON"
else
  fail "operator approval ceremony emits valid JSON"
fi

if json_assert "$CEREMONY_OUT" "assert payload['operator_approval_ceremony_status'] == 'draft_only'; assert payload['signability'] == 'not_signable'; assert payload['executability'] == 'not_executable'; assert payload['required_approval_phrase']; assert payload['required_approval_phrase'].startswith('I reviewed operator approval ceremony ')"; then
  pass "operator approval ceremony reports draft-only exact approval phrase"
else
  printf '%s\n' "$CEREMONY_OUT"
  fail "operator approval ceremony reports draft-only exact approval phrase"
fi

if json_assert "$CEREMONY_OUT" "assert payload['operator_approval_token_issued'] is False; assert payload['no_token_issued'] is True"; then
  pass "operator approval ceremony issues no approval token"
else
  printf '%s\n' "$CEREMONY_OUT"
  fail "operator approval ceremony issues no approval token"
fi

if json_assert "$CEREMONY_OUT" "assert 'signature' not in payload; assert payload['production_signature_available'] is False; assert payload['no_signature_created'] is True"; then
  pass "operator approval ceremony creates no signature"
else
  printf '%s\n' "$CEREMONY_OUT"
  fail "operator approval ceremony creates no signature"
fi

if json_assert "$CEREMONY_OUT" "forbidden = {'action', 'actions', 'execute_command', 'apply_command', 'rollback_command', 'approval_token'}; assert forbidden.isdisjoint(payload.keys()); assert payload['execution_enabled'] is False; assert payload['no_execution_enabled'] is True"; then
  pass "operator approval ceremony exposes no execution path"
else
  printf '%s\n' "$CEREMONY_OUT"
  fail "operator approval ceremony exposes no execution path"
fi

if json_assert "$CEREMONY_OUT" "assert payload['execute_real_status'] == 'disabled'; assert payload['repo_root_execution_enabled'] is False; assert payload['repo_root_mutation_allowed'] is False; assert payload['write_tools_enabled'] is False"; then
  pass "operator approval ceremony keeps production blocked"
else
  printf '%s\n' "$CEREMONY_OUT"
  fail "operator approval ceremony keeps production blocked"
fi

README_HASH_AFTER="$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "operator approval ceremony leaves repo hash unchanged"
else
  fail "operator approval ceremony leaves repo hash unchanged"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

echo "operator_approval_ceremony_proof: PASS"
echo
echo "=== Operator Approval Ceremony Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1