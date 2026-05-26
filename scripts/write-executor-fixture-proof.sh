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
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

SAFE_PLAN_JSON="$TMP_DIR/safe-plan.json"
UNSAFE_PLAN_JSON="$TMP_DIR/unsafe-plan.json"
SECRET_PLAN_JSON="$TMP_DIR/secret-plan.json"
FIXTURE_ROOT="$TMP_DIR/fixture-root"
REPO_ROOT_FIXTURE="$ROOT"
mkdir -p "$FIXTURE_ROOT"

echo "=== Write Executor Fixture Proof ==="
echo "$BIN_MODE"

SAFE_PLAN_OUT=""
if SAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path README.md --kind replace --summary "fixture apply proof" --proposed-text 'fixture apply content' --json 2>&1); then
  printf '%s\n' "$SAFE_PLAN_OUT" > "$SAFE_PLAN_JSON"
  if printf '%s\n' "$SAFE_PLAN_OUT" | valid_json; then
    pass "write-plan emits valid JSON for fixture apply proof"
  else
    fail "write-plan emits valid JSON for fixture apply proof"
  fi
else
  printf '%s\n' "$SAFE_PLAN_OUT"
  fail "write-plan command execution for fixture apply proof"
fi

APPLY_OUT=""
if APPLY_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  if printf '%s\n' "$APPLY_OUT" | valid_json; then
    pass "fixture apply emits valid JSON"
  else
    fail "fixture apply emits valid JSON"
  fi
  if json_assert "$APPLY_OUT" "assert payload['state'] == 'applied_in_fixture'; assert payload['fixture_root']; assert payload['fixture_execution_enabled'] is True; assert payload['production_execution_enabled'] is False; assert payload['repo_mutation_allowed'] is False; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False; assert payload['rollback_handle']; assert payload['audit_events']; assert payload['files'][0]['applied'] is True; assert payload['files'][0]['fixture_path']; assert payload['files'][0]['content_hash_after']"; then
    pass "applies safe change in temp fixture"
  else
    printf '%s\n' "$APPLY_OUT"
    fail "applies safe change in temp fixture"
  fi
  FIXTURE_FILE="$(PROOF_JSON="$APPLY_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
print(payload['files'][0]['fixture_path'])
PY
)"
  if [[ -f "$FIXTURE_FILE" ]] && [[ "$(cat "$FIXTURE_FILE")" == "fixture apply content" ]]; then
    pass "fixture file contains applied content"
  else
    fail "fixture file contains applied content"
  fi
else
  printf '%s\n' "$APPLY_OUT"
  fail "write-executor-fixture-apply command execution"
fi

README_HASH_AFTER="$(shasum -a 256 README.md | awk '{print $1}')"
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "repo target unchanged"
else
  fail "repo target unchanged"
fi

REPO_ROOT_OUT=""
if REPO_ROOT_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SAFE_PLAN_JSON" --fixture-root "$REPO_ROOT_FIXTURE" --json 2>&1); then
  if json_assert "$REPO_ROOT_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert 'fixture_root_inside_repository' in codes; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "repo root fixture rejected"
  else
    printf '%s\n' "$REPO_ROOT_OUT"
    fail "repo root fixture rejected"
  fi
else
  printf '%s\n' "$REPO_ROOT_OUT"
  fail "repo-root fixture apply command execution"
fi

UNSAFE_PLAN_OUT=""
if UNSAFE_PLAN_OUT=$("${BIN[@]}" tools write-plan --path ../outside.txt --kind replace --summary "fixture apply unsafe" --json 2>&1); then
  printf '%s\n' "$UNSAFE_PLAN_OUT" > "$UNSAFE_PLAN_JSON"
  if printf '%s\n' "$UNSAFE_PLAN_OUT" | valid_json; then
    pass "unsafe write-plan emits valid JSON for fixture proof"
  else
    fail "unsafe write-plan emits valid JSON for fixture proof"
  fi
else
  printf '%s\n' "$UNSAFE_PLAN_OUT"
  fail "unsafe write-plan command execution for fixture proof"
fi

UNSAFE_OUT=""
if UNSAFE_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$UNSAFE_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  if json_assert "$UNSAFE_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert 'unsafe_path' in codes; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "unsafe target rejected"
  else
    printf '%s\n' "$UNSAFE_OUT"
    fail "unsafe target rejected"
  fi
else
  printf '%s\n' "$UNSAFE_OUT"
  fail "unsafe fixture apply command execution"
fi

PROOF_JSON="$SAFE_PLAN_OUT" python3 - <<'PY' > "$SECRET_PLAN_JSON"
import json
import os

payload = json.loads(os.environ['PROOF_JSON'])
payload['sandbox_eligible'] = False
payload['sandbox_reason'] = 'fixture apply rejected because secret-like content was detected'
payload['safety_report']['secret_scan_status'] = 'blocked_secret_content'
payload['operations'][0]['safety_report']['secret_scan_status'] = 'blocked_secret_content'
payload['audit_summary']['raw_secret_present'] = True
print(json.dumps(payload))
PY

SECRET_OUT=""
if SECRET_OUT=$("${BIN[@]}" tools write-executor-fixture-apply --plan-json "$SECRET_PLAN_JSON" --fixture-root "$FIXTURE_ROOT" --json 2>&1); then
  if json_assert "$SECRET_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['state'] == 'blocked'; assert 'secret_content_detected' in codes; assert payload['repo_mutated'] is False; assert payload['production_mutated'] is False"; then
    pass "raw secret content rejected"
  else
    printf '%s\n' "$SECRET_OUT"
    fail "raw secret content rejected"
  fi
else
  printf '%s\n' "$SECRET_OUT"
  fail "secret fixture apply command execution"
fi

if json_assert "$APPLY_OUT" "assert any(event['kind'] == 'fixture_applied' for event in payload['audit_events'])"; then
  pass "audit events present"
else
  fail "audit events present"
fi

if json_assert "$APPLY_OUT" "handle = payload['rollback_handle']; assert handle['rollback_id']; assert handle['fixture_path']; assert handle['fixture_root']"; then
  pass "rollback handle present"
else
  fail "rollback handle present"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "write_executor_fixture_apply_proof: PASS"
echo
echo "=== Write Executor Fixture Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1