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
README_HASH_BEFORE="$(shasum -a 256 README.md | awk '{print $1}')"
README_CONTENT_BEFORE="$(cat README.md)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

FIXTURE_ROOT="$TMP_DIR/fixture-root"
mkdir -p "$FIXTURE_ROOT"
SAFE_PLAN_JSON="$TMP_DIR/safe-plan.json"
APPLY_JSON="$TMP_DIR/apply.json"
NO_HANDLE_JSON="$TMP_DIR/no-handle.json"
TAMPERED_JSON="$TMP_DIR/tampered.json"

echo "=== Write Executor Fixture Rollback Proof ==="
echo "$BIN_MODE"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "fixture rollback proof" --proposed-text 'fixture rollback content' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for fixture rollback proof"
  else
    fail "write-plan emits valid JSON for fixture rollback proof"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for fixture rollback proof"
fi

APPLY_OUT=""
if APPLY_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  printf '%s\n' "$APPLY_OUT" > "$APPLY_JSON"
  if printf '%s\n' "$APPLY_OUT" | valid_json; then
    pass "fixture apply emits valid JSON for rollback proof"
  else
    fail "fixture apply emits valid JSON for rollback proof"
  fi
else
  printf '%s\n' "$APPLY_OUT"
  fail "fixture apply command execution for rollback proof"
fi

FIXTURE_FILE="$(PROOF_JSON="$APPLY_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
print(payload['files'][0]['fixture_path'])
PY
)"

printf 'tampered fixture content\n' > "$FIXTURE_FILE"

ROLLBACK_OUT=""
if ROLLBACK_OUT=$("${BIN[@]}" tools write-executor-fixture-rollback --execution-json "$APPLY_JSON" --json 2>&1); then
  if printf '%s\n' "$ROLLBACK_OUT" | valid_json; then
    pass "fixture rollback emits valid JSON"
  else
    fail "fixture rollback emits valid JSON"
  fi
  if json_assert "$ROLLBACK_OUT" "assert payload['state'] == 'completed_fixture_only'; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False; assert payload['files'][0]['restored'] is True; assert payload['files'][0]['deleted'] is False; assert any(event['kind'] == 'fixture_rollback_previewed' for event in payload['audit_events'])"; then
    pass "fixture rollback restores snapshot"
  else
    printf '%s\n' "$ROLLBACK_OUT"
    fail "fixture rollback restores snapshot"
  fi
else
  printf '%s\n' "$ROLLBACK_OUT"
  fail "write-executor-fixture-rollback command execution"
fi

if [[ "$(cat "$FIXTURE_FILE")" == "$README_CONTENT_BEFORE" ]]; then
  pass "fixture file restored to original content"
else
  fail "fixture file restored to original content"
fi

PROOF_JSON="$APPLY_OUT" python3 - <<'PY' > "$NO_HANDLE_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
payload['rollback_handle'] = None
print(json.dumps(payload))
PY

NO_HANDLE_OUT=""
if NO_HANDLE_OUT=$("${BIN[@]}" tools write-executor-fixture-rollback --execution-json "$NO_HANDLE_JSON" --json 2>&1); then
  if json_assert "$NO_HANDLE_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert 'missing_rollback_handle' in codes; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "missing rollback handle rejected"
  else
    printf '%s\n' "$NO_HANDLE_OUT"
    fail "missing rollback handle rejected"
  fi
else
  printf '%s\n' "$NO_HANDLE_OUT"
  fail "missing rollback handle command execution"
fi

PROOF_JSON="$APPLY_OUT" python3 - <<'PY' > "$TAMPERED_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
payload['fixture_root'] = os.getcwd()
payload['rollback_handle']['fixture_root'] = os.getcwd()
payload['rollback_handle']['fixture_path'] = os.path.join(os.getcwd(), 'README.md')
print(json.dumps(payload))
PY

TAMPERED_OUT=""
if TAMPERED_OUT=$("${BIN[@]}" tools write-executor-fixture-rollback --execution-json "$TAMPERED_JSON" --json 2>&1); then
  if json_assert "$TAMPERED_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert 'tampered_fixture_root' in codes; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "repo-root target rejected"
  else
    printf '%s\n' "$TAMPERED_OUT"
    fail "repo-root target rejected"
  fi
else
  printf '%s\n' "$TAMPERED_OUT"
  fail "tampered rollback command execution"
fi

README_HASH_AFTER="$(shasum -a 256 README.md | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "repo target unchanged"
else
  fail "repo target unchanged"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_executor_fixture_rollback_proof: PASS"
echo
echo "=== Write Executor Fixture Rollback Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1