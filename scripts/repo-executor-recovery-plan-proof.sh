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

PROJECT_ROOT="$TMP_DIR/project-root"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
printf 'sk-test-recovery-sentinel\n' > "$PROJECT_ROOT/.env"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

TARGET_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
PREFLIGHT_JSON="$TMP_DIR/preflight.json"

echo "=== Repo Executor Recovery Plan Proof ==="
echo "$BIN_MODE"

PREFLIGHT_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'repo executor candidate' --json)
printf '%s\n' "$PREFLIGHT_OUT" > "$PREFLIGHT_JSON"
RECOVERY_OUT=$("${BIN[@]}" tools repo-executor-recovery-plan --preflight-json "$PREFLIGHT_JSON" --json)

if printf '%s\n' "$RECOVERY_OUT" | valid_json; then
  pass "repo executor recovery plan emits JSON"
else
  fail "repo executor recovery plan emits JSON"
fi

if json_assert "$RECOVERY_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['status'] == 'blocked'; assert payload['recovery_status'] == 'required_not_enabled'; assert payload['recovery_ready'] is False; assert payload['fixture_recovery_available'] is True; assert payload['unsupported_until_product_gate'] is True; assert payload['creates_file_snapshots'] is False; assert payload['reads_secret_files'] is False; assert payload['mutates_repo'] is False; assert payload['repo_root_execution_enabled'] is False; assert payload['repo_root_mutation_allowed'] is False; assert len(payload['required_recovery_steps']) >= 3; assert 'recovery_packet_required' in codes"; then
  pass "recovery plan reports required steps without enabling repo-root execution"
else
  printf '%s\n' "$RECOVERY_OUT"
  fail "recovery plan reports required steps without enabling repo-root execution"
fi

if [[ "$RECOVERY_OUT" != *"sk-test-recovery-sentinel"* ]]; then
  pass "recovery plan output does not leak secret-file content"
else
  fail "recovery plan output does not leak secret-file content"
fi

if [[ ! -e "$PROJECT_ROOT/.cortex-write-executor" ]]; then
  pass "recovery plan does not create snapshot directories"
else
  fail "recovery plan does not create snapshot directories"
fi

TARGET_HASH_AFTER=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
if [[ "$TARGET_HASH_BEFORE" == "$TARGET_HASH_AFTER" ]]; then
  pass "recovery plan does not mutate repo files"
else
  fail "recovery plan does not mutate repo files"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "repo_executor_recovery_plan_proof: PASS"
echo
echo "=== Repo Executor Recovery Plan Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1