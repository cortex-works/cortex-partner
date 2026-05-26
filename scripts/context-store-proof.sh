#!/usr/bin/env bash
set -euo pipefail

PASS=0
FAIL=0
TMP_DATA_DIR=""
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

cleanup() {
  if [[ -n "$TMP_DATA_DIR" && -d "$TMP_DATA_DIR" ]]; then
    rm -rf "$TMP_DATA_DIR"
  fi
}
trap cleanup EXIT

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

TMP_DATA_DIR=$(mktemp -d)

echo "=== Context Store Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR: $TMP_DATA_DIR"

INGEST_OUT=""
if INGEST_OUT=$(env CORTEX_DATA_DIR="$TMP_DATA_DIR" "${BIN[@]}" context ingest --workflow diff_triage --max-tokens 2500 --project-id proof --json 2>&1); then
  if printf '%s\n' "$INGEST_OUT" | valid_json; then
    pass "context ingest JSON parses"
  else
    printf '%s\n' "$INGEST_OUT"
    fail "context ingest JSON parses"
  fi

  if json_assert "$INGEST_OUT" "pack = payload['context_pack']; stored = payload['stored']; assert payload['ok'] is True; assert payload['persisted'] is True; assert payload['project_id'] == 'proof'; assert stored['pack_id'].startswith('ctxpack_'); assert stored['trace_id'].startswith('ctxtrace_'); assert stored['selected_capsules'] > 0; assert pack['selected_capsules']"; then
    pass "context ingest persists pack metadata"
  else
    fail "context ingest persists pack metadata"
  fi

  if [[ -f "$TMP_DATA_DIR/cortex.db" ]]; then
    pass "context ingest creates local db"
  else
    fail "context ingest creates local db"
  fi

  if printf '%s\n' "$INGEST_OUT" | grep -Eq "$SECRET_RE"; then
    fail "context ingest output contains secret-like marker"
  else
    pass "context ingest output has no secret-like marker"
  fi
else
  printf '%s\n' "$INGEST_OUT"
  fail "context ingest command"
fi

QUERY_OUT=""
if QUERY_OUT=$(env CORTEX_DATA_DIR="$TMP_DATA_DIR" "${BIN[@]}" context query --text "context capsule" --project-id proof --limit 5 --json 2>&1); then
  if printf '%s\n' "$QUERY_OUT" | valid_json; then
    pass "context query JSON parses"
  else
    printf '%s\n' "$QUERY_OUT"
    fail "context query JSON parses"
  fi

  if json_assert "$QUERY_OUT" "assert payload['ok'] is True; assert payload['project_id'] == 'proof'; assert payload['hit_count'] > 0; assert payload['hits'][0]['item_id'].startswith('cap_'); assert payload['hits'][0]['score'] > 0; assert payload['hits'][0]['matched_terms'] > 0"; then
    pass "context query returns persisted capsules"
  else
    fail "context query returns persisted capsules"
  fi

  if printf '%s\n' "$QUERY_OUT" | grep -Eq "$SECRET_RE"; then
    fail "context query output contains secret-like marker"
  else
    pass "context query output has no secret-like marker"
  fi
else
  printf '%s\n' "$QUERY_OUT"
  fail "context query command"
fi

if [[ "$FAIL" -eq 0 ]]; then
  PROOF_STATUS=PASS
fi

echo "context_store_proof: $PROOF_STATUS"
echo "passes: $PASS"
echo "failures: $FAIL"

if [[ "$FAIL" -ne 0 ]]; then
  exit 1
fi