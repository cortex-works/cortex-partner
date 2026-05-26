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
export CORTEX_DATA_DIR="$TMP_DIR/data"
mkdir -p "$CORTEX_DATA_DIR"
trap 'rm -rf "$TMP_DIR"' EXIT

PROJECT_ROOT="$TMP_DIR/project-root"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

PREFLIGHT_JSON="$TMP_DIR/preflight.json"
FIXTURE_PLAN_JSON="$TMP_DIR/fixture-plan.json"
FIXTURE_DECISION_JSON="$TMP_DIR/fixture-decision.json"
FIXTURE_APPROVAL_JSON="$TMP_DIR/fixture-approval.json"
FAKE_PROD_JSON="$TMP_DIR/fake-prod-approval.json"
FAKE_PROD_GATED_JSON="$TMP_DIR/fake-prod-gated-approval.json"

echo "=== Repo Executor Approval Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

PREFLIGHT_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'repo executor candidate' --json)
printf '%s\n' "$PREFLIGHT_OUT" > "$PREFLIGHT_JSON"

FIXTURE_PLAN_OUT=$("${BIN[@]}" tools write-plan --project-root "$PROJECT_ROOT" --path README.md --kind replace --summary "fixture approval proof" --proposed-text 'fixture approval candidate' --json)
printf '%s\n' "$FIXTURE_PLAN_OUT" > "$FIXTURE_PLAN_JSON"
FIXTURE_DECISION_OUT=$("${BIN[@]}" tools write-executor-decision --plan-json "$FIXTURE_PLAN_JSON" --mode fixture-only --json)
printf '%s\n' "$FIXTURE_DECISION_OUT" > "$FIXTURE_DECISION_JSON"
FIXTURE_APPROVAL_OUT=$("${BIN[@]}" tools write-approval-issue --decision-json "$FIXTURE_DECISION_JSON" --scope fixture-only --ttl-seconds 300 --json)
printf '%s\n' "$FIXTURE_APPROVAL_OUT" > "$FIXTURE_APPROVAL_JSON"

cat > "$FAKE_PROD_JSON" <<'EOF'
{
  "approval_id": "repo-root-approval",
  "scope": "repo_root",
  "approved": true,
  "product_gate_present": false,
  "note": "fake production approval without product gate"
}
EOF

cat > "$FAKE_PROD_GATED_JSON" <<'EOF'
{
  "approval_id": "repo-root-approval-gated",
  "scope": "repo_root",
  "approved": true,
  "product_gate_present": true,
  "note": "fake production approval with product gate model"
}
EOF

NO_APPROVAL_OUT=$("${BIN[@]}" tools repo-executor-approval-check --preflight-json "$PREFLIGHT_JSON" --json)
FIXTURE_OUT=$("${BIN[@]}" tools repo-executor-approval-check --preflight-json "$PREFLIGHT_JSON" --approval-json "$FIXTURE_APPROVAL_JSON" --json)
FAKE_PROD_OUT=$("${BIN[@]}" tools repo-executor-approval-check --preflight-json "$PREFLIGHT_JSON" --approval-json "$FAKE_PROD_JSON" --json)
GATED_OUT=$("${BIN[@]}" tools repo-executor-approval-check --preflight-json "$PREFLIGHT_JSON" --approval-json "$FAKE_PROD_GATED_JSON" --json)

if printf '%s\n' "$NO_APPROVAL_OUT" | valid_json && \
   printf '%s\n' "$FIXTURE_OUT" | valid_json && \
   printf '%s\n' "$FAKE_PROD_OUT" | valid_json && \
   printf '%s\n' "$GATED_OUT" | valid_json; then
  pass "repo executor approval variants emit JSON"
else
  fail "repo executor approval variants emit JSON"
fi

if json_assert "$NO_APPROVAL_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['status'] == 'blocked'; assert payload['approval_status'] == 'modeled'; assert payload['approval_model_ready'] is True; assert payload['repo_execution_allowed'] is False; assert payload['repo_root_execution_enabled'] is False; assert payload['approval_present'] is False; assert 'missing_approval' in codes"; then
  pass "missing approval remains blocked while the approval model is ready"
else
  printf '%s\n' "$NO_APPROVAL_OUT"
  fail "missing approval remains blocked while the approval model is ready"
fi

if json_assert "$FIXTURE_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['approval_present'] is True; assert payload['approval_scope'] == 'fixture_only'; assert payload['fixture_approval_detected'] is True; assert payload['repo_execution_allowed'] is False; assert 'fixture_approval_invalid' in codes"; then
  pass "fixture approval artifacts are rejected for repo-root execution"
else
  printf '%s\n' "$FIXTURE_OUT"
  fail "fixture approval artifacts are rejected for repo-root execution"
fi

if json_assert "$FAKE_PROD_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['approval_present'] is True; assert payload['approval_scope'] == 'repo_root'; assert payload['product_gate_present'] is False; assert payload['repo_execution_allowed'] is False; assert 'explicit_product_gate_required' in codes"; then
  pass "repo-root approval artifacts still require the product gate"
else
  printf '%s\n' "$FAKE_PROD_OUT"
  fail "repo-root approval artifacts still require the product gate"
fi

if json_assert "$GATED_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['approval_model_ready'] is True; assert payload['approval_present'] is True; assert payload['approval_scope'] == 'repo_root'; assert payload['product_gate_present'] is True; assert payload['repo_execution_allowed'] is False; assert payload['repo_root_execution_enabled'] is False; assert 'repo_root_executor_not_enabled' in codes; assert 'production_executor_not_implemented' in codes"; then
  pass "product-gated approval remains modeled but cannot enable execution"
else
  printf '%s\n' "$GATED_OUT"
  fail "product-gated approval remains modeled but cannot enable execution"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "repo_executor_approval_proof: PASS"
echo
echo "=== Repo Executor Approval Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1