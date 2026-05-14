#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

SELF_TEST=false
if [[ "${1:-}" == "--self-test" ]]; then
  SELF_TEST=true
fi

PASS=0
FAIL=0
WARN=0

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

key_scripts=(
  scripts/write-plan-dry-run-proof.sh
  scripts/write-executor-decision-proof.sh
  scripts/write-fixture-apply-proof.sh
  scripts/write-fixture-rollback-proof.sh
  scripts/write-production-guard-proof.sh
  scripts/write-limited-executor-chain-proof.sh
  scripts/write-executor-fixture-proof.sh
  scripts/write-executor-fixture-rollback-proof.sh
  scripts/write-executor-production-guard-proof.sh
  scripts/write-sandbox-preview-proof.sh
  scripts/write-rollback-preview-proof.sh
  scripts/write-approval-model-proof.sh
  scripts/write-approval-issue-proof.sh
  scripts/write-plan-audit-proof.sh
  scripts/write-audit-ledger-proof.sh
  scripts/write-approval-issuer-proof.sh
  scripts/write-audit-ledger-persistence-proof.sh
  scripts/write-recovery-packet-proof.sh
  scripts/repo-executor-preflight-proof.sh
  scripts/repo-executor-approval-proof.sh
  scripts/repo-executor-recovery-plan-proof.sh
  scripts/repo-executor-disabled-proof.sh
  scripts/execute-real-status-proof.sh
  scripts/operator-approval-ceremony-proof.sh
  scripts/approval-issuer-status-proof.sh
  scripts/signing-policy-status-proof.sh
  scripts/mcp-signing-policy-boundary-proof.sh
  scripts/approval-validation-chain-proof.sh
  scripts/validation-chain-status-proof.sh
  scripts/mcp-validation-chain-boundary-proof.sh
  scripts/explicit-enablement-status-proof.sh
  scripts/mcp-explicit-enablement-boundary-proof.sh
  scripts/recovery-snapshot-status-proof.sh
  scripts/recovery-restore-validation-proof.sh
  scripts/production-audit-ledger-status-proof.sh
  scripts/patch-application-status-proof.sh
  scripts/write-readiness-decision-proof.sh
  scripts/write-readiness-architecture-proof.sh
  scripts/write-readiness-freeze-proof.sh
  scripts/architecture-next-proof.sh
  scripts/write-fixture-safety-chain-proof.sh
  scripts/write-preflight-proof.sh
  scripts/write-confirmation-proof.sh
  scripts/write-recovery-drill-proof.sh
  scripts/mcp-limited-executor-boundary-proof.sh
  scripts/mcp-write-plan-proof.sh
  scripts/mcp-write-executor-boundary-proof.sh
  scripts/mcp-write-safety-metadata-proof.sh
  scripts/mcp-write-preflight-metadata-proof.sh
  scripts/mcp-write-readiness-freeze-proof.sh
  scripts/mcp-architecture-next-proof.sh
  scripts/mcp-repo-executor-boundary-proof.sh
  scripts/mcp-execute-real-boundary-proof.sh
  scripts/mcp-approval-signing-boundary-proof.sh
  scripts/mcp-recovery-boundary-proof.sh
  scripts/dashboard-snapshot-api-proof.sh
  scripts/dashboard-partner-api-proof.sh
  scripts/dashboard-planner-browser-proof.sh
  scripts/mcp-resource-read-proof.sh
  scripts/mcp-ide-dogfood-proof.sh
  scripts/compact-snapshot-store-proof.sh
  scripts/partner-command-surface-proof.sh
  scripts/partner-context-budget-proof.sh
  scripts/token-optimization-proof.sh
  scripts/normal-verify.sh
  scripts/normal-verify-self-test.sh
  scripts/package-code-review-bundle.sh
)

cortex_bin_scripts=(
  scripts/write-plan-dry-run-proof.sh
  scripts/write-executor-decision-proof.sh
  scripts/write-fixture-apply-proof.sh
  scripts/write-fixture-rollback-proof.sh
  scripts/write-production-guard-proof.sh
  scripts/write-limited-executor-chain-proof.sh
  scripts/write-executor-fixture-proof.sh
  scripts/write-executor-fixture-rollback-proof.sh
  scripts/write-executor-production-guard-proof.sh
  scripts/write-sandbox-preview-proof.sh
  scripts/write-rollback-preview-proof.sh
  scripts/write-approval-model-proof.sh
  scripts/write-approval-issue-proof.sh
  scripts/write-plan-audit-proof.sh
  scripts/write-audit-ledger-proof.sh
  scripts/write-approval-issuer-proof.sh
  scripts/write-audit-ledger-persistence-proof.sh
  scripts/write-recovery-packet-proof.sh
  scripts/repo-executor-preflight-proof.sh
  scripts/repo-executor-approval-proof.sh
  scripts/repo-executor-recovery-plan-proof.sh
  scripts/repo-executor-disabled-proof.sh
  scripts/execute-real-status-proof.sh
  scripts/operator-approval-ceremony-proof.sh
  scripts/approval-issuer-status-proof.sh
  scripts/signing-policy-status-proof.sh
  scripts/mcp-signing-policy-boundary-proof.sh
  scripts/approval-validation-chain-proof.sh
  scripts/validation-chain-status-proof.sh
  scripts/mcp-validation-chain-boundary-proof.sh
  scripts/explicit-enablement-status-proof.sh
  scripts/mcp-explicit-enablement-boundary-proof.sh
  scripts/recovery-snapshot-status-proof.sh
  scripts/recovery-restore-validation-proof.sh
  scripts/production-audit-ledger-status-proof.sh
  scripts/patch-application-status-proof.sh
  scripts/write-readiness-decision-proof.sh
  scripts/write-readiness-architecture-proof.sh
  scripts/write-readiness-freeze-proof.sh
  scripts/architecture-next-proof.sh
  scripts/write-fixture-safety-chain-proof.sh
  scripts/write-preflight-proof.sh
  scripts/write-confirmation-proof.sh
  scripts/write-recovery-drill-proof.sh
  scripts/mcp-limited-executor-boundary-proof.sh
  scripts/mcp-write-plan-proof.sh
  scripts/mcp-write-executor-boundary-proof.sh
  scripts/mcp-write-safety-metadata-proof.sh
  scripts/mcp-write-preflight-metadata-proof.sh
  scripts/mcp-write-readiness-freeze-proof.sh
  scripts/mcp-architecture-next-proof.sh
  scripts/mcp-repo-executor-boundary-proof.sh
  scripts/mcp-execute-real-boundary-proof.sh
  scripts/mcp-approval-signing-boundary-proof.sh
  scripts/mcp-recovery-boundary-proof.sh
  scripts/dashboard-snapshot-api-proof.sh
  scripts/dashboard-partner-api-proof.sh
  scripts/mcp-resource-read-proof.sh
  scripts/mcp-ide-dogfood-proof.sh
  scripts/compact-snapshot-store-proof.sh
  scripts/partner-command-surface-proof.sh
  scripts/partner-context-budget-proof.sh
  scripts/token-optimization-proof.sh
  scripts/normal-verify.sh
)

json_scripts=(
  scripts/write-plan-dry-run-proof.sh
  scripts/write-executor-decision-proof.sh
  scripts/write-fixture-apply-proof.sh
  scripts/write-fixture-rollback-proof.sh
  scripts/write-production-guard-proof.sh
  scripts/write-limited-executor-chain-proof.sh
  scripts/write-executor-fixture-proof.sh
  scripts/write-executor-fixture-rollback-proof.sh
  scripts/write-executor-production-guard-proof.sh
  scripts/write-sandbox-preview-proof.sh
  scripts/write-rollback-preview-proof.sh
  scripts/write-approval-model-proof.sh
  scripts/write-approval-issue-proof.sh
  scripts/write-plan-audit-proof.sh
  scripts/write-audit-ledger-proof.sh
  scripts/write-approval-issuer-proof.sh
  scripts/write-audit-ledger-persistence-proof.sh
  scripts/write-recovery-packet-proof.sh
  scripts/repo-executor-preflight-proof.sh
  scripts/repo-executor-approval-proof.sh
  scripts/repo-executor-recovery-plan-proof.sh
  scripts/repo-executor-disabled-proof.sh
  scripts/execute-real-status-proof.sh
  scripts/operator-approval-ceremony-proof.sh
  scripts/approval-issuer-status-proof.sh
  scripts/signing-policy-status-proof.sh
  scripts/mcp-signing-policy-boundary-proof.sh
  scripts/approval-validation-chain-proof.sh
  scripts/validation-chain-status-proof.sh
  scripts/mcp-validation-chain-boundary-proof.sh
  scripts/explicit-enablement-status-proof.sh
  scripts/mcp-explicit-enablement-boundary-proof.sh
  scripts/recovery-snapshot-status-proof.sh
  scripts/recovery-restore-validation-proof.sh
  scripts/production-audit-ledger-status-proof.sh
  scripts/patch-application-status-proof.sh
  scripts/write-readiness-decision-proof.sh
  scripts/write-readiness-architecture-proof.sh
  scripts/write-readiness-freeze-proof.sh
  scripts/write-fixture-safety-chain-proof.sh
  scripts/write-preflight-proof.sh
  scripts/write-confirmation-proof.sh
  scripts/write-recovery-drill-proof.sh
  scripts/mcp-limited-executor-boundary-proof.sh
  scripts/mcp-write-plan-proof.sh
  scripts/mcp-write-executor-boundary-proof.sh
  scripts/mcp-write-safety-metadata-proof.sh
  scripts/mcp-write-preflight-metadata-proof.sh
  scripts/mcp-write-readiness-freeze-proof.sh
  scripts/mcp-repo-executor-boundary-proof.sh
  scripts/mcp-execute-real-boundary-proof.sh
  scripts/mcp-approval-signing-boundary-proof.sh
  scripts/mcp-recovery-boundary-proof.sh
  scripts/dashboard-snapshot-api-proof.sh
  scripts/dashboard-partner-api-proof.sh
  scripts/mcp-resource-read-proof.sh
  scripts/mcp-ide-dogfood-proof.sh
  scripts/compact-snapshot-store-proof.sh
  scripts/partner-command-surface-proof.sh
  scripts/partner-context-budget-proof.sh
  scripts/token-optimization-proof.sh
  scripts/normal-verify-self-test.sh
)

local_only_scripts=(
  scripts/write-plan-dry-run-proof.sh
  scripts/write-executor-decision-proof.sh
  scripts/write-fixture-apply-proof.sh
  scripts/write-fixture-rollback-proof.sh
  scripts/write-production-guard-proof.sh
  scripts/write-limited-executor-chain-proof.sh
  scripts/write-executor-fixture-proof.sh
  scripts/write-executor-fixture-rollback-proof.sh
  scripts/write-executor-production-guard-proof.sh
  scripts/write-sandbox-preview-proof.sh
  scripts/write-rollback-preview-proof.sh
  scripts/write-approval-model-proof.sh
  scripts/write-approval-issue-proof.sh
  scripts/write-plan-audit-proof.sh
  scripts/write-audit-ledger-proof.sh
  scripts/write-approval-issuer-proof.sh
  scripts/write-audit-ledger-persistence-proof.sh
  scripts/write-recovery-packet-proof.sh
  scripts/repo-executor-preflight-proof.sh
  scripts/repo-executor-approval-proof.sh
  scripts/repo-executor-recovery-plan-proof.sh
  scripts/repo-executor-disabled-proof.sh
  scripts/execute-real-status-proof.sh
  scripts/operator-approval-ceremony-proof.sh
  scripts/approval-issuer-status-proof.sh
  scripts/signing-policy-status-proof.sh
  scripts/mcp-signing-policy-boundary-proof.sh
  scripts/approval-validation-chain-proof.sh
  scripts/validation-chain-status-proof.sh
  scripts/mcp-validation-chain-boundary-proof.sh
  scripts/explicit-enablement-status-proof.sh
  scripts/mcp-explicit-enablement-boundary-proof.sh
  scripts/recovery-snapshot-status-proof.sh
  scripts/recovery-restore-validation-proof.sh
  scripts/production-audit-ledger-status-proof.sh
  scripts/patch-application-status-proof.sh
  scripts/write-readiness-decision-proof.sh
  scripts/write-readiness-architecture-proof.sh
  scripts/write-readiness-freeze-proof.sh
  scripts/write-fixture-safety-chain-proof.sh
  scripts/write-preflight-proof.sh
  scripts/write-confirmation-proof.sh
  scripts/write-recovery-drill-proof.sh
  scripts/mcp-limited-executor-boundary-proof.sh
  scripts/mcp-write-plan-proof.sh
  scripts/mcp-write-executor-boundary-proof.sh
  scripts/mcp-write-safety-metadata-proof.sh
  scripts/mcp-write-preflight-metadata-proof.sh
  scripts/mcp-write-readiness-freeze-proof.sh
  scripts/mcp-repo-executor-boundary-proof.sh
  scripts/mcp-execute-real-boundary-proof.sh
  scripts/mcp-approval-signing-boundary-proof.sh
  scripts/mcp-recovery-boundary-proof.sh
  scripts/dashboard-snapshot-api-proof.sh
  scripts/dashboard-partner-api-proof.sh
  scripts/dashboard-planner-browser-proof.sh
  scripts/mcp-resource-read-proof.sh
  scripts/mcp-ide-dogfood-proof.sh
  scripts/compact-snapshot-store-proof.sh
  scripts/partner-command-surface-proof.sh
  scripts/partner-context-budget-proof.sh
  scripts/token-optimization-proof.sh
  scripts/normal-verify-self-test.sh
)

contains() {
  local path="$1"
  local pattern="$2"
  rg -q "$pattern" "$path"
}

contains_fixed() {
  local path="$1"
  local text="$2"
  rg -F -q -- "$text" "$path"
}

require_contains() {
  local path="$1"
  local pattern="$2"
  local label="$3"
  if contains "$path" "$pattern"; then
    pass "$label"
  else
    fail "$label"
  fi
}

require_contains_fixed() {
  local path="$1"
  local text="$2"
  local label="$3"
  if contains_fixed "$path" "$text"; then
    pass "$label"
  else
    fail "$label"
  fi
}

has_pass_fail_count() {
  local path="$1"
  contains "$path" 'PASS|Passed|passed|PASSED' && contains "$path" 'FAIL|Failed|failed|FAILED'
}

has_json_parse_guard() {
  local path="$1"
  contains "$path" 'valid_json|json\.load|jq|python3 -m json\.tool'
}

has_local_provider_guard() {
  local path="$1"
  contains "$path" 'unset CORTEX_ENABLE_REAL_PROVIDERS' \
    && contains "$path" 'unset CORTEX_ENABLE_REAL_EXECUTION' \
    && contains "$path" 'unset CORTEX_RELEASE_MODE'
}

line_has_allowed_false_pass_exception() {
  local path="$1"
  local line_number="$2"
  local line="$3"
  local previous_line=""

  if [[ "$line_number" -gt 1 ]]; then
    previous_line="$(sed -n "$((line_number - 1))p" "$path")"
  fi

  [[ "$line" == *"allowed-false-pass-exception"* ]] && return 0
  [[ "$previous_line" == *"allowed-false-pass-exception"* ]] && return 0
  [[ "$line" =~ kill\  ]] && return 0
  [[ "$line" =~ wait\  ]] && return 0
  [[ "$line" =~ rm\ -r?f\  ]] && return 0
  [[ "$line" =~ tail\ -n\  ]] && return 0
  [[ "$line" =~ diff\ -u\  ]] && return 0
  [[ "$line" =~ unset\  ]] && return 0

  return 1
}

check_no_uncommented_or_true_core_assertions() {
  local path="$1"
  local found=0
  local line_number line

  while IFS=: read -r line_number line; do
    if ! line_has_allowed_false_pass_exception "$path" "$line_number" "$line"; then
      echo "    suspicious || true in $path:$line_number: $line"
      found=1
    fi
  done < <(rg -n '\|\| true' "$path" || true)

  if [[ "$found" -eq 0 ]]; then
    pass "$path has no uncommented core-assertion || true pattern"
  else
    fail "$path has no uncommented core-assertion || true pattern"
  fi
}

has_uncommented_or_true_core_assertions() {
  local path="$1"
  local line_number line

  while IFS=: read -r line_number line; do
    if ! line_has_allowed_false_pass_exception "$path" "$line_number" "$line"; then
      return 0
    fi
  done < <(rg -n '\|\| true' "$path" || true)

  return 1
}

check_no_bare_echo_pass() {
  local path="$1"
  local found=0
  local line_number line

  while IFS=: read -r line_number line; do
    echo "    suspicious bare PASS echo in $path:$line_number: $line"
    found=1
  done < <(rg -n 'echo "PASS(:| |")' "$path" || true)

  if [[ "$found" -eq 0 ]]; then
    pass "$path has no suspicious bare echo PASS pattern"
  else
    fail "$path has no suspicious bare echo PASS pattern"
  fi
}

has_bare_echo_pass() {
  local path="$1"
  if rg -n 'echo "PASS(:| |")' "$path" >/dev/null 2>&1; then
    return 0
  fi
  return 1
}

run_self_test() {
  local temp_dir bad_script clean_script
  temp_dir=$(mktemp -d)
  trap 'rm -rf "$temp_dir"' EXIT

  bad_script="$temp_dir/bad-proof.sh"
  cat > "$bad_script" <<'EOF'
#!/usr/bin/env bash
echo "PASS"
critical_check() { [[ 1 -eq 1 ]] || true; }
python3 - <<'PYEOF'
try:
    raise RuntimeError("boom")
except: pass
PYEOF
EOF
  chmod +x "$bad_script"

  clean_script="$temp_dir/clean-proof.sh"
  cat > "$clean_script" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
PASS=0
FAIL=0
if [[ 1 -eq 1 ]]; then
  PASS=$((PASS + 1))
else
  FAIL=$((FAIL + 1))
fi
if [[ "$FAIL" -eq 0 ]]; then
  echo "proof: PASS"
  exit 0
fi
echo "proof: FAIL"
exit 1
EOF
  chmod +x "$clean_script"

  echo "=== Normal Proof Meta Audit Self-Test ==="

  if has_bare_echo_pass "$bad_script"; then
    pass "self-test detects bare echo PASS in bad script"
  else
    fail "self-test detects bare echo PASS in bad script"
  fi

  if has_uncommented_or_true_core_assertions "$bad_script"; then
    pass "self-test detects critical assertion with || true in bad script"
  else
    fail "self-test detects critical assertion with || true in bad script"
  fi

  if rg -n 'except:\s*pass' "$bad_script" >/dev/null 2>&1; then
    pass "self-test detects embedded Python except: pass in bad script"
  else
    fail "self-test detects embedded Python except: pass in bad script"
  fi

  if ! has_bare_echo_pass "$clean_script"; then
    pass "self-test accepts clean script without bare PASS echo"
  else
    fail "self-test accepts clean script without bare PASS echo"
  fi

  if ! has_uncommented_or_true_core_assertions "$clean_script"; then
    pass "self-test accepts clean script without || true"
  else
    fail "self-test accepts clean script without || true"
  fi

  if ! rg -n 'except:\s*pass' "$clean_script" >/dev/null 2>&1; then
    pass "self-test accepts clean script without except: pass"
  else
    fail "self-test accepts clean script without except: pass"
  fi

  echo ""
  echo "=== Self-Test: $PASS passed, $FAIL failed ==="
  if [[ "$FAIL" -eq 0 ]]; then
    echo "normal_proof_meta_audit: SELF-TEST PASS"
    exit 0
  fi
  echo "normal_proof_meta_audit: SELF-TEST FAIL"
  exit 1
}

if [[ "$SELF_TEST" == "true" ]]; then
  run_self_test
fi

echo "=== Normal Proof Meta Audit ==="

echo "--- existence and executable bits ---"
for path in "${key_scripts[@]}"; do
  if [[ -f "$path" ]]; then
    pass "$path exists"
  else
    fail "$path exists"
    continue
  fi

  if [[ -x "$path" ]]; then
    pass "$path is executable"
  else
    fail "$path is executable"
  fi
done

echo "--- required semantic markers ---"
require_contains_fixed scripts/dashboard-snapshot-api-proof.sh "/api/tools/snapshots/status" "dashboard snapshot proof checks status endpoint"
require_contains_fixed scripts/dashboard-snapshot-api-proof.sh "curl" "dashboard snapshot proof uses real HTTP curl requests"
require_contains_fixed scripts/mcp-resource-read-proof.sh "resources/templates/list" "MCP resource proof checks resources/templates/list"
require_contains_fixed scripts/mcp-resource-read-proof.sh "initialize_capabilities_checked" "MCP resource proof checks initialize capability shape"
require_contains_fixed scripts/compact-snapshot-store-proof.sh "snapshot-list" "compact snapshot proof checks snapshot-list"
require_contains_fixed scripts/compact-snapshot-store-proof.sh "snapshot-read" "compact snapshot proof checks snapshot-read"
require_contains_fixed scripts/compact-snapshot-store-proof.sh "read_mode" "compact snapshot proof checks read_mode"
require_contains_fixed scripts/mcp-ide-dogfood-proof.sh "--json" "MCP IDE dogfood proof supports --json"
require_contains_fixed scripts/normal-verify.sh "dashboard-snapshot-api-proof.sh" "normal verify includes dashboard snapshot API proof"
require_contains_fixed scripts/proof-health-summary.sh "write_sandbox_preview_proof" "proof health summary tracks sandbox preview proof"
require_contains_fixed scripts/proof-health-summary.sh "write_executor_decision_proof" "proof health summary tracks write executor decision proof"
require_contains_fixed scripts/proof-health-summary.sh "write_fixture_apply_proof" "proof health summary tracks Batch G fixture apply proof"
require_contains_fixed scripts/proof-health-summary.sh "write_fixture_rollback_proof" "proof health summary tracks Batch G fixture rollback proof"
require_contains_fixed scripts/proof-health-summary.sh "write_production_guard_proof" "proof health summary tracks Batch G production guard proof"
require_contains_fixed scripts/proof-health-summary.sh "limited_executor_chain_proof" "proof health summary tracks limited executor chain proof"
require_contains_fixed scripts/proof-health-summary.sh "write_executor_fixture_apply_proof" "proof health summary tracks fixture apply proof"
require_contains_fixed scripts/proof-health-summary.sh "write_executor_fixture_rollback_proof" "proof health summary tracks fixture rollback proof"
require_contains_fixed scripts/proof-health-summary.sh "write_executor_production_guard_proof" "proof health summary tracks production guard proof"
require_contains_fixed scripts/proof-health-summary.sh "write_rollback_preview_proof" "proof health summary tracks rollback preview proof"
require_contains_fixed scripts/proof-health-summary.sh "write_approval_issue_proof" "proof health summary tracks approval issue proof"
require_contains_fixed scripts/proof-health-summary.sh "write_audit_ledger_proof" "proof health summary tracks audit ledger proof"
require_contains_fixed scripts/proof-health-summary.sh "write_approval_issuer_proof" "proof health summary tracks approval issuer proof"
require_contains_fixed scripts/proof-health-summary.sh "write_audit_ledger_persistence_proof" "proof health summary tracks persistent audit ledger proof"
require_contains_fixed scripts/proof-health-summary.sh "write_recovery_packet_proof" "proof health summary tracks recovery packet proof"
require_contains_fixed scripts/proof-health-summary.sh "repo_executor_preflight_proof" "proof health summary tracks repo executor preflight proof"
require_contains_fixed scripts/proof-health-summary.sh "repo_executor_approval_proof" "proof health summary tracks repo executor approval proof"
require_contains_fixed scripts/proof-health-summary.sh "repo_executor_recovery_plan_proof" "proof health summary tracks repo executor recovery proof"
require_contains_fixed scripts/proof-health-summary.sh "repo_executor_disabled_proof" "proof health summary tracks repo executor disabled proof"
require_contains_fixed scripts/proof-health-summary.sh "fixture_safety_chain_proof" "proof health summary tracks fixture safety chain proof"
require_contains_fixed scripts/proof-health-summary.sh "write_preflight_proof" "proof health summary tracks write preflight proof"
require_contains_fixed scripts/proof-health-summary.sh "write_confirmation_proof" "proof health summary tracks write confirmation proof"
require_contains_fixed scripts/proof-health-summary.sh "write_recovery_drill_proof" "proof health summary tracks write recovery drill proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_limited_executor_boundary_proof" "proof health summary tracks MCP limited executor boundary proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_write_executor_boundary_proof" "proof health summary tracks MCP write executor boundary proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_write_safety_metadata_proof" "proof health summary tracks MCP write safety metadata proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_write_preflight_metadata_proof" "proof health summary tracks MCP write preflight metadata proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_write_readiness_freeze_proof" "proof health summary tracks MCP write readiness freeze proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_repo_executor_boundary_proof" "proof health summary tracks MCP repo executor boundary proof"
require_contains_fixed scripts/proof-health-summary.sh "execute_real_status" "proof health summary reports Execute Real status"
require_contains_fixed scripts/proof-health-summary.sh "execute_real_available" "proof health summary reports Execute Real availability"
require_contains_fixed scripts/proof-health-summary.sh "operator_approval_ceremony_status" "proof health summary reports operator approval ceremony status"
require_contains_fixed scripts/proof-health-summary.sh "operator_approval_token_issued" "proof health summary reports operator approval token state"
require_contains_fixed scripts/proof-health-summary.sh "approval_issuer_status" "proof health summary reports approval issuer status"
require_contains_fixed scripts/proof-health-summary.sh "approval_issuer_available" "proof health summary reports approval issuer availability"
require_contains_fixed scripts/proof-health-summary.sh "production_token_issuance_available" "proof health summary reports production token issuance availability"
require_contains_fixed scripts/proof-health-summary.sh "signing_policy_status" "proof health summary reports signing policy status"
require_contains_fixed scripts/proof-health-summary.sh "signing_available" "proof health summary reports signing availability"
require_contains_fixed scripts/proof-health-summary.sh "production_signature_available" "proof health summary reports production signature availability"
require_contains_fixed scripts/proof-health-summary.sh "approval_validation_status" "proof health summary reports approval validation status"
require_contains_fixed scripts/proof-health-summary.sh "recovery_snapshot_status" "proof health summary reports recovery snapshot status"
require_contains_fixed scripts/proof-health-summary.sh "snapshot_capture_available" "proof health summary reports snapshot capture availability"
require_contains_fixed scripts/proof-health-summary.sh "restore_available" "proof health summary reports restore availability"
require_contains_fixed scripts/proof-health-summary.sh "repo_root_snapshot_allowed" "proof health summary reports repo-root snapshot allowance"
require_contains_fixed scripts/proof-health-summary.sh "recovery_restore_validation_status" "proof health summary reports recovery restore validation status"
require_contains_fixed scripts/proof-health-summary.sh "restore_allowed" "proof health summary reports restore allowance"
require_contains_fixed scripts/proof-health-summary.sh "production_audit_ledger_status" "proof health summary reports production audit ledger status"
require_contains_fixed scripts/proof-health-summary.sh "production_audit_write_available" "proof health summary reports production audit write availability"
require_contains_fixed scripts/proof-health-summary.sh "tamper_evidence_required" "proof health summary reports production audit tamper evidence requirement"
require_contains_fixed scripts/proof-health-summary.sh "append_only_required" "proof health summary reports production audit append-only requirement"
require_contains_fixed scripts/proof-health-summary.sh "external_export_required" "proof health summary reports production audit external export requirement"
require_contains_fixed scripts/proof-health-summary.sh "patch_application_status" "proof health summary reports patch application status"
require_contains_fixed scripts/proof-health-summary.sh "apply_available" "proof health summary reports patch apply availability"
require_contains_fixed scripts/proof-health-summary.sh "no_patch_applied" "proof health summary reports no patch applied state"
require_contains_fixed scripts/proof-health-summary.sh "write_readiness_status" "proof health summary reports write readiness status"
require_contains_fixed scripts/proof-health-summary.sh "enablement_allowed" "proof health summary reports enablement allowance"
require_contains_fixed scripts/proof-health-summary.sh "write_readiness_freeze_status" "proof health summary reports write readiness freeze status"
require_contains_fixed scripts/proof-health-summary.sh "write_readiness_final_decision_required" "proof health summary reports final write decision required"
require_contains_fixed scripts/proof-health-summary.sh "write_readiness_stop_option_present" "proof health summary reports stop option presence"
require_contains_fixed scripts/proof-health-summary.sh "write_readiness_future_enablement_option_present" "proof health summary reports future enablement option presence"
require_contains_fixed scripts/proof-health-summary.sh "repo_root_write_controls_present" "proof health summary reports repo-root write control presence"
require_contains_fixed scripts/proof-health-summary.sh "mcp_execute_real_metadata_only" "proof health summary reports MCP Execute Real metadata-only state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_execute_real_write_tools" "proof health summary reports MCP Execute Real write tool state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_approval_signing_metadata_only" "proof health summary reports MCP approval signing metadata-only state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_approval_signing_write_tools" "proof health summary reports MCP approval signing write tool state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_recovery_metadata_only" "proof health summary reports MCP recovery metadata-only state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_recovery_write_tools" "proof health summary reports MCP recovery write tool state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_production_audit_metadata_only" "proof health summary reports MCP production audit metadata-only state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_production_audit_write_tools" "proof health summary reports MCP production audit write tool state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_patch_application_metadata_only" "proof health summary reports MCP patch application metadata-only state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_patch_application_write_tools" "proof health summary reports MCP patch application write tool state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_write_readiness_freeze_status" "proof health summary reports MCP write readiness freeze status"
require_contains_fixed scripts/proof-health-summary.sh "mcp_write_readiness_freeze_write_tools" "proof health summary reports MCP write readiness freeze write tool state"
require_contains_fixed scripts/proof-health-summary.sh "execute_real_status_proof" "proof health summary tracks Execute Real status proof"
require_contains_fixed scripts/proof-health-summary.sh "operator_approval_ceremony_proof" "proof health summary tracks operator approval ceremony proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_execute_real_boundary_proof" "proof health summary tracks MCP Execute Real boundary proof"
require_contains_fixed scripts/proof-health-summary.sh "approval_issuer_status_proof" "proof health summary tracks approval issuer status proof"
require_contains_fixed scripts/proof-health-summary.sh "signing_policy_status_proof" "proof health summary tracks signing policy status proof"
require_contains_fixed scripts/proof-health-summary.sh "approval_validation_chain_proof" "proof health summary tracks approval validation chain proof"
require_contains_fixed scripts/proof-health-summary.sh "validation_chain_status" "proof health summary reports validation chain status"
require_contains_fixed scripts/proof-health-summary.sh "validation_passed" "proof health summary reports validation pass state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_validation_chain_metadata_only" "proof health summary reports MCP validation chain metadata-only state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_validation_chain_write_tools" "proof health summary reports MCP validation chain write tool state"
require_contains_fixed scripts/proof-health-summary.sh "validation_chain_status_proof" "proof health summary tracks validation chain status proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_validation_chain_boundary_proof" "proof health summary tracks MCP validation chain boundary proof"
require_contains_fixed scripts/proof-health-summary.sh "explicit_enablement_status" "proof health summary reports explicit enablement status"
require_contains_fixed scripts/proof-health-summary.sh "execute_real_allowed" "proof health summary reports explicit enablement Execute Real allowance"
require_contains_fixed scripts/proof-health-summary.sh "repo_root_execution_allowed" "proof health summary reports explicit enablement repo-root allowance"
require_contains_fixed scripts/proof-health-summary.sh "mcp_explicit_enablement_metadata_only" "proof health summary reports MCP explicit enablement metadata-only state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_explicit_enablement_write_tools" "proof health summary reports MCP explicit enablement write tool state"
require_contains_fixed scripts/proof-health-summary.sh "explicit_enablement_status_proof" "proof health summary tracks explicit enablement status proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_explicit_enablement_boundary_proof" "proof health summary tracks MCP explicit enablement boundary proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp_approval_signing_boundary_proof" "proof health summary tracks MCP approval signing boundary proof"
require_contains_fixed scripts/proof-health-summary.sh "recovery_snapshot_status_proof" "proof health summary tracks recovery snapshot status proof"
require_contains_fixed scripts/proof-health-summary.sh "recovery_restore_validation_proof" "proof health summary tracks recovery restore validation proof"
require_contains_fixed scripts/proof-health-summary.sh "production_audit_ledger_status_proof" "proof health summary tracks production audit ledger status proof"
require_contains_fixed scripts/proof-health-summary.sh "patch_application_status_proof" "proof health summary tracks patch application status proof"
require_contains_fixed scripts/proof-health-summary.sh "write_readiness_decision_proof" "proof health summary tracks write readiness decision proof"
require_contains_fixed scripts/proof-health-summary.sh "write-readiness-architecture-proof.sh" "proof health summary runs the write readiness architecture proof script"
require_contains_fixed scripts/proof-health-summary.sh "write_readiness_freeze_proof" "proof health summary tracks write readiness freeze proof"
require_contains_fixed scripts/proof-health-summary.sh "write-readiness-freeze-proof.sh" "proof health summary runs the write readiness freeze proof script"
require_contains_fixed scripts/proof-health-summary.sh "architecture_next_status" "proof health summary reports architecture-next status"
require_contains_fixed scripts/proof-health-summary.sh "continuous_architecture_work_allowed" "proof health summary reports continuous architecture work allowance"
require_contains_fixed scripts/proof-health-summary.sh "irreversible_actions_blocked" "proof health summary reports irreversible actions blocked"
require_contains_fixed scripts/proof-health-summary.sh "release_actions_blocked" "proof health summary reports release actions blocked"
require_contains_fixed scripts/proof-health-summary.sh "live_provider_actions_blocked" "proof health summary reports live-provider actions blocked"
require_contains_fixed scripts/proof-health-summary.sh "production_write_actions_blocked" "proof health summary reports production-write actions blocked"
require_contains_fixed scripts/proof-health-summary.sh "architecture_next_proof" "proof health summary tracks architecture-next proof"
require_contains_fixed scripts/proof-health-summary.sh "architecture-next-proof.sh" "proof health summary runs the architecture-next proof script"
require_contains_fixed scripts/proof-health-summary.sh "mcp_recovery_boundary_proof" "proof health summary tracks MCP recovery boundary proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp-write-readiness-freeze-proof.sh" "proof health summary runs the MCP write readiness freeze proof script"
require_contains_fixed scripts/proof-health-summary.sh "mcp_architecture_next_status" "proof health summary reports MCP architecture-next status"
require_contains_fixed scripts/proof-health-summary.sh "mcp_architecture_next_proof" "proof health summary tracks MCP architecture-next proof"
require_contains_fixed scripts/proof-health-summary.sh "mcp-architecture-next-proof.sh" "proof health summary runs the MCP architecture-next proof script"
require_contains_fixed scripts/proof-health-summary.sh "sandbox_preview_available" "proof health summary reports sandbox preview availability"
require_contains_fixed scripts/proof-health-summary.sh "write_executor_state" "proof health summary reports write executor state"
require_contains_fixed scripts/proof-health-summary.sh "fixture_apply_preview_available" "proof health summary reports fixture apply proof availability"
require_contains_fixed scripts/proof-health-summary.sh "fixture_rollback_preview_available" "proof health summary reports fixture rollback proof availability"
require_contains_fixed scripts/proof-health-summary.sh "fixture_executor_proof_available" "proof health summary reports fixture executor proof availability"
require_contains_fixed scripts/proof-health-summary.sh "fixture_executor_status" "proof health summary reports fixture executor status"
require_contains_fixed scripts/proof-health-summary.sh "approval_issue_preview_available" "proof health summary reports approval issue preview availability"
require_contains_fixed scripts/proof-health-summary.sh "audit_ledger_preview_available" "proof health summary reports audit ledger preview availability"
require_contains_fixed scripts/proof-health-summary.sh "write_approval_issuer_status" "proof health summary reports approval issuer status"
require_contains_fixed scripts/proof-health-summary.sh "write_audit_ledger_status" "proof health summary reports audit ledger status"
require_contains_fixed scripts/proof-health-summary.sh "write_recovery_packet_status" "proof health summary reports recovery packet status"
require_contains_fixed scripts/proof-health-summary.sh "repo_executor_design_status" "proof health summary reports repo executor design status"
require_contains_fixed scripts/proof-health-summary.sh "repo_executor_preflight_status" "proof health summary reports repo executor preflight status"
require_contains_fixed scripts/proof-health-summary.sh "repo_executor_approval_status" "proof health summary reports repo executor approval status"
require_contains_fixed scripts/proof-health-summary.sh "repo_executor_recovery_status" "proof health summary reports repo executor recovery status"
require_contains_fixed scripts/proof-health-summary.sh "repo_root_execution_enabled" "proof health summary keeps repo-root execution disabled"
require_contains_fixed scripts/proof-health-summary.sh "repo_root_mutation_allowed" "proof health summary keeps repo-root mutation disabled"
require_contains_fixed scripts/proof-health-summary.sh "mcp_repo_executor_metadata_only" "proof health summary reports MCP repo executor metadata-only state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_repo_executor_write_tools" "proof health summary reports MCP repo executor write tool state"
require_contains_fixed scripts/proof-health-summary.sh "production_guard_status" "proof health summary reports production guard status"
require_contains_fixed scripts/proof-health-summary.sh "limited_executor_preflight_status" "proof health summary reports limited executor preflight status"
require_contains_fixed scripts/proof-health-summary.sh "staged_confirmation_status" "proof health summary reports staged confirmation status"
require_contains_fixed scripts/proof-health-summary.sh "recovery_drill_status" "proof health summary reports recovery drill status"
require_contains_fixed scripts/proof-health-summary.sh "limited_executor_chain_proof" "proof health summary reports limited executor chain proof"
require_contains_fixed scripts/proof-health-summary.sh "production_approval_available" "proof health summary reports production approval availability"
require_contains_fixed scripts/proof-health-summary.sh "production_recovery_available" "proof health summary reports production recovery availability"
require_contains_fixed scripts/proof-health-summary.sh "production_execute_real_available" "proof health summary reports Execute Real availability"
require_contains_fixed scripts/proof-health-summary.sh "execute_real_button_present" "proof health summary reports Execute Real button presence"
require_contains_fixed scripts/proof-health-summary.sh "production_execution_enabled" "proof health summary keeps production execution disabled"
require_contains_fixed scripts/proof-health-summary.sh "production_write_executor_available" "proof health summary reports production executor availability"
require_contains_fixed scripts/proof-health-summary.sh "repo_mutation_by_executor" "proof health summary reports repo mutation by executor"
require_contains_fixed scripts/proof-health-summary.sh "mcp_write_execute_tools" "proof health summary reports MCP write execute tools state"
require_contains_fixed scripts/proof-health-summary.sh "repo_mutation_by_limited_executor" "proof health summary reports limited executor repo mutation state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_executable_write_tools" "proof health summary reports MCP executable write tools state"
require_contains_fixed scripts/proof-health-summary.sh "mcp_fixture_executor_status_available" "proof health summary reports MCP fixture executor status availability"
require_contains_fixed scripts/proof-health-summary.sh "mcp_production_guard_status_available" "proof health summary reports MCP production guard status availability"
require_contains_fixed scripts/write-readiness-freeze-proof.sh "write_readiness_freeze_proof: PASS" "write readiness freeze proof reports PASS"
require_contains_fixed scripts/write-readiness-freeze-proof.sh "recommended_next_decision: stop_or_authorize_future_enablement_design" "write readiness freeze proof reports final recommendation"
require_contains_fixed scripts/architecture-next-proof.sh "architecture_next_proof: PASS" "architecture-next proof reports PASS"
require_contains_fixed scripts/architecture-next-proof.sh "continuous_architecture_work_allowed: true" "architecture-next proof reports continuous architecture work allowance"
require_contains_fixed scripts/mcp-write-readiness-freeze-proof.sh "mcp_write_readiness_freeze_proof: PASS" "MCP write readiness freeze proof reports PASS"
require_contains_fixed scripts/mcp-write-readiness-freeze-proof.sh "dry_run_only" "MCP write readiness freeze proof checks dry-run metadata boundary"
require_contains_fixed scripts/mcp-architecture-next-proof.sh "mcp_architecture_next_proof: PASS" "MCP architecture-next proof reports PASS"
require_contains_fixed scripts/mcp-architecture-next-proof.sh "cortex.architecture_next_status" "MCP architecture-next proof checks the MCP tool name"
require_contains_fixed scripts/package-code-review-bundle.sh "BASE_REF" "code review bundle supports BASE_REF"
require_contains_fixed scripts/package-code-review-bundle.sh "large_file_patches" "code review bundle has patch-only large-file handling"
require_contains_fixed scripts/package-code-review-bundle.sh "full_file_max_bytes" "code review bundle records full_file_max_bytes"
require_contains_fixed scripts/package-code-review-bundle.sh "patch_included=true" "code review bundle records patch_included=true coverage"

echo "--- proof shape ---"
for path in "${key_scripts[@]}"; do
  if has_pass_fail_count "$path"; then
    pass "$path exposes PASS/FAIL counts or status"
  else
    fail "$path exposes PASS/FAIL counts or status"
  fi
done

for path in "${cortex_bin_scripts[@]}"; do
  if contains_fixed "$path" "CORTEX_BIN"; then
    pass "$path uses CORTEX_BIN or a CORTEX_BIN-derived companion when available"
  else
    fail "$path uses CORTEX_BIN or a CORTEX_BIN-derived companion when available"
  fi
done

for path in "${json_scripts[@]}"; do
  if has_json_parse_guard "$path"; then
    pass "$path has JSON parse guards"
  else
    fail "$path has JSON parse guards"
  fi
done

for path in "${local_only_scripts[@]}"; do
  if has_local_provider_guard "$path"; then
    pass "$path disables live-provider/release-mode env gates"
  else
    fail "$path disables live-provider/release-mode env gates"
  fi
done

echo "--- false-pass guards ---"
for path in "${key_scripts[@]}"; do
  check_no_uncommented_or_true_core_assertions "$path"
  check_no_bare_echo_pass "$path"
done

if rg -n 'except:\s*pass' "${key_scripts[@]}"; then
  fail "no embedded Python uses except: pass"
else
  pass "no embedded Python uses except: pass"
fi

if rg -n 'CORTEX_ENABLE_(REAL_PROVIDERS|REAL_EXECUTION|LIVE_PROVIDER_DOGFOOD|LIVE_PARTNER_DOGFOOD|NATIVE_LOOP_LIVE_PROOF)=true' "${key_scripts[@]}"; then
  fail "proof scripts do not enable live providers by default"
else
  pass "proof scripts do not enable live providers by default"
fi

if contains_fixed scripts/dashboard-planner-browser-proof.sh "does not create screenshots" \
  && contains_fixed scripts/dashboard-planner-browser-proof.sh "snapshot_release_artifacts"; then
  pass "dashboard browser proof guards screenshot/log review artifact drift"
else
  fail "dashboard browser proof guards screenshot/log review artifact drift"
fi

echo ""
echo "=== Normal Proof Meta Audit: $PASS passed, $FAIL failed, $WARN warned ==="
if [[ "$FAIL" -eq 0 ]]; then
  echo "normal_proof_meta_audit: PASS"
  exit 0
else
  echo "normal_proof_meta_audit: FAIL"
  exit 1
fi
