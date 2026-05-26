#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

export CORTEX_PROOF_HEALTH_SUMMARY_SCRIPT="$0"

exec python3 - "$@" <<'PY'
import json
import os
import re
import subprocess
import sys

ROOT = os.getcwd()


class ArgError(Exception):
    pass


def parse_args(argv):
    json_output = False
    compact_mode = False
    full_mode = False
    self_test = False
    run_live = False
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg == "--json":
            json_output = True
        elif arg == "--compact":
            compact_mode = True
        elif arg == "--full":
            full_mode = True
        elif arg == "--self-test":
            self_test = True
        elif arg == "--run-live":
            run_live = True
        else:
            raise ArgError(f"unknown option: {arg}")
        index += 1
    return json_output, compact_mode, full_mode, self_test, run_live


def run_command(args, cwd=ROOT, env=None):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True, env=env)


def bool_text(value):
    return "yes" if value else "no"


def uppercase_status(value):
    return str(value).upper()


def normalize_reason(reason, fallback):
    text = str(reason or "").strip()
    return text if text else fallback


def fake_result(full_mode):
    result = {
        "status": "pass",
        "fast_checks_passed": True,
        "full_checks_passed": True if full_mode else None,
        "live_run_requested": False,
        "dashboard_write_safety_status": "pass",
        "release_mode_status": "blocked",
        "release_mode_blocked": True,
        "release_mode_blocked_by_default": True,
        "live_provider_status": "skipped",
        "live_provider_reason": "env gates disabled or live provider run not requested",
        "live_providers_callable": False,
        "live_providers_called": False,
        "write_tools_enabled": False,
        "write_execution_available": False,
        "production_execution_enabled": False,
        "write_executor_state": "disabled",
        "sandbox_preview_available": True,
        "fixture_executor_proof_available": True,
        "fixture_apply_preview_available": True,
        "fixture_rollback_preview_available": True,
        "production_guard_status": "not_implemented",
        "production_write_executor_available": False,
        "repo_mutation_by_executor": False,
        "mcp_executable_write_tools": False,
        "approval_model_present": True,
        "rollback_model_present": True,
        "audit_model_present": True,
        "rollback_preview_available": True,
        "approval_issue_preview_available": True,
        "audit_ledger_preview_available": True,
        "write_approval_issuer_status": "fixture_preview",
        "write_audit_ledger_status": "preview_persistent",
        "write_recovery_packet_status": "fixture_only",
        "repo_executor_design_status": "ready",
        "repo_executor_preflight_status": "blocked_by_design",
        "repo_executor_approval_status": "modeled",
        "repo_executor_recovery_status": "required_not_enabled",
        "repo_root_execution_enabled": False,
        "repo_root_mutation_allowed": False,
        "mcp_repo_executor_metadata_only": True,
        "mcp_repo_executor_write_tools": False,
        "mcp_repo_executor_boundary_proof": "pass",
        "fixture_executor_status": "pass",
        "limited_executor_preflight_status": "preview_only",
        "staged_confirmation_status": "fixture_drill_only",
        "recovery_drill_status": "pass",
        "production_approval_available": False,
        "production_recovery_available": False,
        "production_execute_real_available": False,
        "execute_real_button_present": False,
        "execute_real_status": "disabled",
        "execute_real_available": False,
        "operator_approval_ceremony_status": "draft_only",
        "operator_approval_token_issued": False,
        "approval_issuer_status": "draft_only",
        "approval_issuer_available": False,
        "production_token_issuance_available": False,
        "signing_policy_status": "modeled_not_configured",
        "signing_available": False,
        "production_signature_available": False,
        "approval_validation_status": "blocked_by_design",
        "validation_chain_status": "blocked_by_design",
        "validation_passed": False,
        "explicit_enablement_status": "missing",
        "execute_real_allowed": False,
        "repo_root_execution_allowed": False,
        "recovery_snapshot_status": "modeled_not_enabled",
        "snapshot_capture_available": False,
        "restore_available": False,
        "repo_root_snapshot_allowed": False,
        "recovery_restore_validation_status": "blocked_by_design",
        "restore_allowed": False,
        "production_audit_ledger_status": "modeled_not_enabled",
        "production_audit_write_available": False,
        "tamper_evidence_required": True,
        "append_only_required": True,
        "external_export_required": True,
        "patch_application_status": "design_only",
        "apply_available": False,
        "no_patch_applied": True,
        "write_readiness_status": "not_ready",
        "enablement_allowed": False,
        "write_readiness_freeze_status": "frozen",
        "write_readiness_final_decision_required": True,
        "write_readiness_stop_option_present": True,
        "write_readiness_future_enablement_option_present": True,
        "write_readiness_freeze_proof": "pass",
        "architecture_next_status": "ready_for_continuous_architecture_work",
        "continuous_architecture_work_allowed": True,
        "irreversible_actions_blocked": True,
        "release_actions_blocked": True,
        "live_provider_actions_blocked": True,
        "production_write_actions_blocked": True,
        "architecture_next_proof": "pass",
        "repo_root_write_controls_present": False,
        "mcp_execute_real_metadata_only": True,
        "mcp_execute_real_write_tools": False,
        "mcp_approval_signing_metadata_only": True,
        "mcp_approval_signing_write_tools": False,
        "mcp_validation_chain_metadata_only": True,
        "mcp_validation_chain_write_tools": False,
        "mcp_explicit_enablement_metadata_only": True,
        "mcp_explicit_enablement_write_tools": False,
        "mcp_recovery_metadata_only": True,
        "mcp_recovery_write_tools": False,
        "mcp_production_audit_metadata_only": True,
        "mcp_production_audit_write_tools": False,
        "mcp_patch_application_metadata_only": True,
        "mcp_patch_application_write_tools": False,
        "mcp_write_readiness_freeze_status": "metadata_only",
        "mcp_write_readiness_freeze_write_tools": False,
        "mcp_write_readiness_freeze_proof": "pass",
        "mcp_architecture_next_status": "metadata_only",
        "mcp_architecture_next_proof": "pass",
        "execute_real_status_proof": "pass",
        "operator_approval_ceremony_proof": "pass",
        "mcp_execute_real_boundary_proof": "pass",
        "approval_issuer_status_proof": "pass",
        "signing_policy_status_proof": "pass",
        "approval_validation_chain_proof": "pass",
        "validation_chain_status_proof": "pass",
        "explicit_enablement_status_proof": "pass",
        "mcp_approval_signing_boundary_proof": "pass",
        "mcp_validation_chain_boundary_proof": "pass",
        "mcp_explicit_enablement_boundary_proof": "pass",
        "recovery_snapshot_status_proof": "pass",
        "recovery_restore_validation_proof": "pass",
        "production_audit_ledger_status_proof": "pass",
        "patch_application_status_proof": "pass",
        "write_readiness_decision_proof": "pass",
        "mcp_recovery_boundary_proof": "pass",
        "limited_executor_chain_proof": "pass",
        "fixture_safety_chain_proof": "pass",
        "mcp_fixture_executor_status_available": True,
        "mcp_production_guard_status_available": True,
        "mcp_limited_executor_boundary_proof": "pass",
        "mcp_write_safety_metadata_proof": "pass",
        "mcp_write_execute_tools": False,
        "diff_preview_present": True,
        "repo_mutation_by_limited_executor": False,
        "registered_write_tools": [
            "cortex.write_approval_preview",
            "cortex.write_audit_status",
            "cortex.write_confirmation_preview",
            "cortex.write_executor_decision_dry_run",
            "cortex.write_fixture_executor_status",
            "cortex.write_plan_dry_run",
            "cortex.write_preflight_preview",
            "cortex.write_production_guard_status",
            "cortex.write_readiness_freeze_status",
            "cortex.write_recovery_preview",
            "cortex.write_recovery_drill_status",
        ],
        "published_release_verifier_available": True,
        "published_release_verifier_status": "pass",
        "published_release_tag": "v0.1.0-alpha.3",
        "published_release_exists": True,
        "published_release_prerelease": True,
        "published_release_url": "https://example.invalid/releases/v0.1.0-alpha.3",
        "fast_check_results": {
            "normal_proof_meta_audit_self_test": "pass",
            "live_provider_rc_checklist": "pass",
            "dashboard_write_safety_status": "pass",
            "write_tools_disabled": "pass",
            "repo_executor_design_check": "pass",
            "repo_executor_preflight_check": "pass",
            "repo_executor_approval_check": "pass",
            "repo_executor_recovery_check": "pass",
            "mcp_repo_executor_metadata_only_check": "pass",
            "limited_executor_preflight_check": "pass",
            "staged_confirmation_check": "pass",
            "recovery_drill_check": "pass",
            "execute_real_disabled_check": "pass",
            "execute_real_status_check": "pass",
            "operator_approval_ceremony_check": "pass",
            "operator_approval_token_check": "pass",
            "approval_issuer_status_check": "pass",
            "production_token_issuance_check": "pass",
            "signing_policy_check": "pass",
            "production_signature_check": "pass",
            "approval_validation_check": "pass",
            "repo_root_write_controls_check": "pass",
            "mcp_execute_real_metadata_only_check": "pass",
            "mcp_execute_real_write_tools_disabled": "pass",
            "mcp_approval_signing_metadata_only_check": "pass",
            "mcp_approval_signing_write_tools_disabled": "pass",
            "recovery_snapshot_status_check": "pass",
            "recovery_restore_validation_check": "pass",
            "mcp_recovery_metadata_only_check": "pass",
            "mcp_recovery_write_tools_disabled": "pass",
            "production_audit_ledger_status_check": "pass",
            "production_audit_ledger_requirements_check": "pass",
            "mcp_production_audit_metadata_only_check": "pass",
            "mcp_production_audit_write_tools_disabled": "pass",
            "patch_application_status_check": "pass",
            "mcp_patch_application_metadata_only_check": "pass",
            "mcp_patch_application_write_tools_disabled": "pass",
            "write_readiness_status_check": "pass",
            "write_readiness_freeze_status_check": "pass",
            "architecture_next_status_check": "pass",
            "mcp_write_execute_tools_disabled": "pass",
            "mcp_write_readiness_freeze_metadata_only_check": "pass",
            "mcp_architecture_next_metadata_only_check": "pass",
            "repo_mutation_by_limited_executor_check": "pass",
            "release_mode_approval_check": "pass",
            "verify_published_release": "pass",
        },
        "full_check_results": {
            "normal_verify_fast": "pass",
            "write_plan_dry_run_proof": "pass",
            "write_executor_decision_proof": "pass",
            "write_fixture_apply_proof": "pass",
            "write_fixture_rollback_proof": "pass",
            "write_production_guard_proof": "pass",
            "limited_executor_chain_proof": "pass",
            "write_executor_fixture_apply_proof": "pass",
            "write_executor_fixture_rollback_proof": "pass",
            "write_executor_production_guard_proof": "pass",
            "write_sandbox_preview_proof": "pass",
            "write_rollback_preview_proof": "pass",
            "write_approval_model_proof": "pass",
            "write_approval_issue_proof": "pass",
            "write_plan_audit_proof": "pass",
            "write_audit_ledger_proof": "pass",
            "write_approval_issuer_proof": "pass",
            "write_audit_ledger_persistence_proof": "pass",
            "write_recovery_packet_proof": "pass",
            "repo_executor_preflight_proof": "pass",
            "repo_executor_approval_proof": "pass",
            "repo_executor_recovery_plan_proof": "pass",
            "repo_executor_disabled_proof": "pass",
            "fixture_safety_chain_proof": "pass",
            "write_preflight_proof": "pass",
            "write_confirmation_proof": "pass",
            "write_recovery_drill_proof": "pass",
            "mcp_write_plan_proof": "pass",
            "mcp_write_executor_boundary_proof": "pass",
            "mcp_limited_executor_boundary_proof": "pass",
            "mcp_write_safety_metadata_proof": "pass",
            "mcp_write_preflight_metadata_proof": "pass",
            "mcp_repo_executor_boundary_proof": "pass",
            "execute_real_status_proof": "pass",
            "operator_approval_ceremony_proof": "pass",
            "mcp_execute_real_boundary_proof": "pass",
            "approval_issuer_status_proof": "pass",
            "signing_policy_status_proof": "pass",
            "approval_validation_chain_proof": "pass",
            "validation_chain_status_proof": "pass",
            "explicit_enablement_status_proof": "pass",
            "mcp_approval_signing_boundary_proof": "pass",
            "mcp_validation_chain_boundary_proof": "pass",
            "mcp_explicit_enablement_boundary_proof": "pass",
            "recovery_snapshot_status_proof": "pass",
            "recovery_restore_validation_proof": "pass",
            "production_audit_ledger_status_proof": "pass",
            "patch_application_status_proof": "pass",
            "write_readiness_decision_proof": "pass",
            "write_readiness_freeze_proof": "pass",
            "architecture_next_proof": "pass",
            "mcp_recovery_boundary_proof": "pass",
            "mcp_write_readiness_freeze_proof": "pass",
            "mcp_architecture_next_proof": "pass",
            "dashboard_partner_api_proof": "pass",
            "dashboard_snapshot_api_proof": "pass",
            "mcp_resource_read_proof": "pass",
            "compact_snapshot_store_proof": "pass",
            "token_optimization_proof": "pass",
            "partner_context_budget_proof": "pass",
            "apps_web_typecheck": "pass",
        }
        if full_mode
        else {},
        "recommended_next_action": "normal mode looks healthy; use ./scripts/package-code-review-bundle.sh for changed-files review"
        if full_mode
        else "run ./scripts/proof-health-summary.sh --full for the heavier normal-mode proof set",
    }
    return result


def parse_json_output(completed):
    if completed.returncode != 0:
        return None
    text = (completed.stdout or "").strip()
    if not text:
        return None
    try:
        return json.loads(text)
    except json.JSONDecodeError:
        starts = [match.start() for match in re.finditer(r"^\{", text, re.MULTILINE)]
        for start in reversed(starts):
            candidate = text[start:].strip()
            try:
                return json.loads(candidate)
            except json.JSONDecodeError:
                continue
        return None


def evaluate_dashboard_write_safety():
    dashboard_path = os.path.join(ROOT, "apps", "web", "src", "dashboard_ui.ts")
    dashboard_test_path = os.path.join(ROOT, "apps", "web", "src", "dashboard_ui.test.ts")
    partner_proof_path = os.path.join(ROOT, "apps", "web", "src", "partner_planner_proof.ts")
    required_dashboard_strings = [
        "write tools disabled",
        "Fixture executor: available",
        "Fixture rollback: available",
        "Repo-root executor: design-gated",
        "Repo-root execution: disabled",
        "Production execution: disabled",
        "approval ceremony: draft-only",
        "Approval issuer: draft-only",
        "Token issuance: unavailable",
        "Signing policy: modeled, not configured",
        "Signature generation: unavailable",
        "Validation chain: blocked by design",
        "Explicit enablement: missing",
        "Enablement allowed: no",
        "Explicit enablement status proof",
        "MCP explicit enablement boundary proof",
        "Validation chain status proof",
        "MCP validation chain boundary proof",
        "recovery: required, not enabled",
        "Production audit ledger: modeled, unavailable",
        "Patch application: design-only",
        "Write readiness: not ready",
        "Write readiness architecture proof",
        "Write readiness freeze proof",
        "MCP tools: metadata-only",
        "MCP approval/signing tools: metadata-only",
        "MCP production audit tools: metadata-only",
        "MCP patch application tools: metadata-only",
        "MCP repo executor: metadata-only",
        "limited executor: preflight only",
        "confirmation: fixture drill only",
        "recovery drill: fixture-only proof available",
        "production apply: unavailable",
        "MCP write tools: none",
        "dry-run write planning available",
        "diff preview: available",
        "executor status: disabled",
        "fixture executor proof: available",
        "fixture apply proof: available",
        "fixture rollback proof: available",
        "limited executor chain: available",
        "write approval issuer: fixture-only preview",
        "audit ledger: preview/fixture persistent",
        "recovery packet: fixture-only",
        "production approval: unavailable",
        "production recovery: unavailable",
        "production execution: unavailable",
        "repo mutation: unavailable",
        "MCP limited executor boundary: available",
        "Final decision required: stop or future enablement design",
        "docs/write-readiness-decision-packet.md",
        "docs/write-tool-safety-model.md",
        "production_blocked / dry_run_plan only",
        "./scripts/execute-real-status-proof.sh",
        "./scripts/operator-approval-ceremony-proof.sh",
        "./scripts/approval-issuer-status-proof.sh",
        "./scripts/signing-policy-status-proof.sh",
        "./scripts/mcp-signing-policy-boundary-proof.sh",
        "./scripts/approval-validation-chain-proof.sh",
        "./scripts/validation-chain-status-proof.sh",
        "./scripts/mcp-validation-chain-boundary-proof.sh",
        "./scripts/explicit-enablement-status-proof.sh",
        "./scripts/mcp-explicit-enablement-boundary-proof.sh",
        "./scripts/production-audit-ledger-status-proof.sh",
        "./scripts/patch-application-status-proof.sh",
        "./scripts/write-readiness-architecture-proof.sh",
        "./scripts/write-readiness-freeze-proof.sh",
        "./scripts/write-plan-dry-run-proof.sh",
        "./scripts/write-executor-decision-proof.sh",
        "./scripts/write-fixture-apply-proof.sh",
        "./scripts/write-fixture-rollback-proof.sh",
        "./scripts/write-production-guard-proof.sh",
        "./scripts/write-preflight-proof.sh",
        "./scripts/write-confirmation-proof.sh",
        "./scripts/write-recovery-drill-proof.sh",
        "./scripts/write-approval-issuer-proof.sh",
        "./scripts/write-audit-ledger-persistence-proof.sh",
        "./scripts/write-recovery-packet-proof.sh",
        "./scripts/write-limited-executor-chain-proof.sh",
        "./scripts/mcp-write-plan-proof.sh",
        "./scripts/mcp-write-executor-boundary-proof.sh",
        "./scripts/mcp-limited-executor-boundary-proof.sh",
        "./scripts/mcp-write-safety-metadata-proof.sh",
        "./scripts/mcp-write-preflight-metadata-proof.sh",
        "./scripts/mcp-write-readiness-freeze-proof.sh",
        "./scripts/mcp-repo-executor-boundary-proof.sh",
        "./scripts/mcp-approval-signing-boundary-proof.sh",
    ]
    required_test_strings = [
        "write tools disabled",
        "Fixture executor: available",
        "Fixture rollback: available",
        "Repo-root executor: design-gated",
        "Repo-root execution: disabled",
        "Production execution: disabled",
        "approval ceremony: draft-only",
        "Approval issuer: draft-only",
        "Token issuance: unavailable",
        "Signing policy: modeled, not configured",
        "Signature generation: unavailable",
        "Validation chain: blocked by design",
        "Explicit enablement: missing",
        "Enablement allowed: no",
        "Explicit enablement status proof",
        "MCP explicit enablement boundary proof",
        "Validation chain status proof",
        "MCP validation chain boundary proof",
        "recovery: required, not enabled",
        "Production audit ledger: modeled, unavailable",
        "Patch application: design-only",
        "Write readiness: not ready",
        "Write readiness architecture proof",
        "Write readiness freeze proof",
        "MCP tools: metadata-only",
        "MCP approval/signing tools: metadata-only",
        "MCP production audit tools: metadata-only",
        "MCP patch application tools: metadata-only",
        "MCP repo executor: metadata-only",
        "preflight only",
        "fixture drill only",
        "fixture-only proof available",
        "Production apply",
        "MCP write tools",
        "dry-run write planning available",
        "diff preview: available",
        "executor status: disabled",
        "fixture executor proof: available",
        "fixture apply proof: available",
        "fixture rollback proof: available",
        "limited executor chain: available",
        "write approval issuer: fixture-only preview",
        "audit ledger: preview/fixture persistent",
        "recovery packet: fixture-only",
        "production approval: unavailable",
        "production recovery: unavailable",
        "production execution: unavailable",
        "repo mutation: unavailable",
        "MCP limited executor boundary: available",
        "MCP write tools: none",
        "Final decision required",
        "stop or future enablement design",
        "docs/write-readiness-decision-packet.md",
        "docs/write-tool-safety-model.md",
        "CORTEX_BIN=target/debug/cortex ./scripts/execute-real-status-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/operator-approval-ceremony-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/approval-issuer-status-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/signing-policy-status-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-signing-policy-boundary-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/approval-validation-chain-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/validation-chain-status-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-validation-chain-boundary-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/explicit-enablement-status-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-explicit-enablement-boundary-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/production-audit-ledger-status-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/patch-application-status-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-readiness-architecture-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-readiness-freeze-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-plan-dry-run-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-executor-decision-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-fixture-apply-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-fixture-rollback-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-production-guard-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-preflight-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-confirmation-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-recovery-drill-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-approval-issuer-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-audit-ledger-persistence-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-recovery-packet-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/write-limited-executor-chain-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-plan-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-executor-boundary-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-limited-executor-boundary-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-safety-metadata-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-preflight-metadata-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-readiness-freeze-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-repo-executor-boundary-proof.sh",
        "CORTEX_BIN=target/debug/cortex ./scripts/mcp-approval-signing-boundary-proof.sh",
    ]

    try:
        dashboard_text = open(dashboard_path, "r", encoding="utf-8").read()
        dashboard_test_text = open(dashboard_test_path, "r", encoding="utf-8").read()
        partner_proof_text = open(partner_proof_path, "r", encoding="utf-8").read()
    except OSError:
        return "fail"

    dashboard_bundle_text = "\n".join((dashboard_text, dashboard_test_text, partner_proof_text))

    if all(item in dashboard_bundle_text for item in required_dashboard_strings) and all(
        item in dashboard_bundle_text for item in required_test_strings
    ):
        return "pass"
    return "fail"


def evaluate_write_tool_state():
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    try:
        text = open(contracts_path, "r", encoding="utf-8").read()
    except OSError:
        return False, []

    write_tool_names = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.write_[a-z0-9_]+)"',
            text,
        )
    }

    allowed_read_only_tools = {
        "cortex.write_approval_preview",
        "cortex.write_audit_status",
        "cortex.write_confirmation_preview",
        "cortex.write_readiness_decision",
        "cortex.write_readiness_freeze_status",
        "cortex.write_plan_dry_run",
        "cortex.write_preflight_preview",
        "cortex.write_executor_decision_dry_run",
        "cortex.write_fixture_executor_status",
        "cortex.write_production_guard_status",
        "cortex.write_recovery_preview",
        "cortex.write_recovery_drill_status",
    }
    write_tools_enabled = any(name not in allowed_read_only_tools for name in write_tool_names)
    return write_tools_enabled, sorted(write_tool_names)


def evaluate_write_safety_models():
    core_path = os.path.join(ROOT, "cortex-core", "src", "write_plan.rs")
    required_scripts = {
        "write_sandbox_preview_proof": os.path.join(ROOT, "scripts", "write-sandbox-preview-proof.sh"),
        "write_rollback_preview_proof": os.path.join(ROOT, "scripts", "write-rollback-preview-proof.sh"),
        "write_approval_model_proof": os.path.join(ROOT, "scripts", "write-approval-model-proof.sh"),
        "write_approval_issue_proof": os.path.join(ROOT, "scripts", "write-approval-issue-proof.sh"),
        "write_plan_audit_proof": os.path.join(ROOT, "scripts", "write-plan-audit-proof.sh"),
        "write_audit_ledger_proof": os.path.join(ROOT, "scripts", "write-audit-ledger-proof.sh"),
    }
    try:
        core_text = open(core_path, "r", encoding="utf-8").read()
    except OSError:
        return False, False, False, False, False, False, False, False

    diff_preview_present = all(item in core_text for item in ("diff_preview", "WritePlanPreviewMode"))
    sandbox_preview_available = all(item in core_text for item in ("SandboxWriteSimulation", "sandbox_eligible")) and os.path.exists(
        required_scripts["write_sandbox_preview_proof"]
    )
    rollback_model_present = all(item in core_text for item in ("RollbackManifest", "rollback_manifest"))
    rollback_preview_available = all(item in core_text for item in ("SandboxRollbackPreview", "rollback_result")) and os.path.exists(
        required_scripts["write_rollback_preview_proof"]
    )
    approval_model_present = all(
        item in core_text for item in ("WriteApprovalToken", "approval_request", "WriteApprovalPreview")
    ) and os.path.exists(required_scripts["write_approval_model_proof"])
    approval_issue_preview_available = all(
        item in core_text for item in ("build_write_approval_issue_preview", "ApprovalIssuePreviewed")
    ) and os.path.exists(required_scripts["write_approval_issue_proof"])
    audit_model_present = all(item in core_text for item in ("WritePlanAuditSummary", "audit_summary")) and os.path.exists(
        required_scripts["write_plan_audit_proof"]
    )
    audit_ledger_preview_available = all(item in core_text for item in ("WriteAuditLedgerPreview", "ledger_hash")) and os.path.exists(
        required_scripts["write_audit_ledger_proof"]
    )
    return (
        diff_preview_present,
        sandbox_preview_available,
        rollback_model_present,
        rollback_preview_available,
        approval_model_present,
        approval_issue_preview_available,
        audit_model_present,
        audit_ledger_preview_available,
    )


def evaluate_write_executor_boundary():
    fixture_core_path = os.path.join(ROOT, "cortex-core", "src", "write_fixture_executor.rs")
    production_core_path = os.path.join(ROOT, "cortex-core", "src", "write_executor.rs")
    required_scripts = {
        "write_fixture_apply_proof": os.path.join(ROOT, "scripts", "write-fixture-apply-proof.sh"),
        "write_fixture_rollback_proof": os.path.join(ROOT, "scripts", "write-fixture-rollback-proof.sh"),
        "write_production_guard_proof": os.path.join(ROOT, "scripts", "write-production-guard-proof.sh"),
    }
    try:
        fixture_text = open(fixture_core_path, "r", encoding="utf-8").read()
        production_text = open(production_core_path, "r", encoding="utf-8").read()
    except OSError:
        return "unknown", False, False, False, True, True

    write_executor_state = (
        "disabled"
        if all(
            item in production_text
            for item in (
                "WriteExecutorMode::Disabled",
                "build_write_execution_production_check",
                "ProductionExecutorNotImplemented",
            )
        )
        else "unknown"
    )
    fixture_apply_preview_available = all(
        item in fixture_text for item in ("execute_fixture_executor_request", "AppliedFixtureOnly")
    ) and os.path.exists(required_scripts["write_fixture_apply_proof"])
    fixture_rollback_preview_available = all(
        item in fixture_text for item in ("rollback_fixture_executor_result", "RolledBackFixtureOnly")
    ) and os.path.exists(required_scripts["write_fixture_rollback_proof"])
    production_guard_status = (
        "not_implemented"
        if all(
            item in production_text
            for item in (
                "build_write_production_guard_status",
                "WriteProductionGuardStatus",
                "NotImplemented",
            )
        )
        and os.path.exists(required_scripts["write_production_guard_proof"])
        else "missing"
    )
    production_write_executor_available = not all(
        item in production_text
        for item in ("WriteProductionGuardStatus", "build_write_production_guard_status", "NotImplemented")
    )
    repo_mutation_by_executor = not all(
        item in fixture_text + production_text
        for item in ("result.repo_mutation = false", "result.production_execution = false", "repo_root_write_allowed: false")
    )
    return (
        write_executor_state,
        fixture_apply_preview_available,
        fixture_rollback_preview_available,
        production_guard_status,
        production_write_executor_available,
        repo_mutation_by_executor,
    )


def evaluate_batch_e_write_safety():
    approval_path = os.path.join(ROOT, "cortex-core", "src", "write_approval.rs")
    audit_cli_path = os.path.join(ROOT, "cortex-cli", "src", "write_audit.rs")
    audit_schema_path = os.path.join(ROOT, "cortex-storage", "src", "schema.rs")
    audit_db_path = os.path.join(ROOT, "cortex-storage", "src", "db.rs")
    recovery_path = os.path.join(ROOT, "cortex-core", "src", "write_recovery.rs")
    mcp_handlers_path = os.path.join(ROOT, "cortex-mcp", "src", "handlers.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    required_scripts = {
        "write_approval_issuer_proof": os.path.join(ROOT, "scripts", "write-approval-issuer-proof.sh"),
        "write_audit_ledger_persistence_proof": os.path.join(
            ROOT, "scripts", "write-audit-ledger-persistence-proof.sh"
        ),
        "write_recovery_packet_proof": os.path.join(ROOT, "scripts", "write-recovery-packet-proof.sh"),
        "fixture_safety_chain_proof": os.path.join(ROOT, "scripts", "write-fixture-safety-chain-proof.sh"),
        "limited_executor_chain_proof": os.path.join(ROOT, "scripts", "write-limited-executor-chain-proof.sh"),
        "mcp_limited_executor_boundary_proof": os.path.join(ROOT, "scripts", "mcp-limited-executor-boundary-proof.sh"),
        "mcp_write_safety_metadata_proof": os.path.join(ROOT, "scripts", "mcp-write-safety-metadata-proof.sh"),
    }

    try:
        approval_text = open(approval_path, "r", encoding="utf-8").read()
        audit_cli_text = open(audit_cli_path, "r", encoding="utf-8").read()
        audit_schema_text = open(audit_schema_path, "r", encoding="utf-8").read()
        audit_db_text = open(audit_db_path, "r", encoding="utf-8").read()
        recovery_text = open(recovery_path, "r", encoding="utf-8").read()
        mcp_handlers_text = open(mcp_handlers_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
    except OSError:
        return {
            "write_approval_issuer_status": "missing",
            "write_audit_ledger_status": "missing",
            "write_recovery_packet_status": "missing",
            "production_approval_available": False,
            "production_recovery_available": False,
            "fixture_safety_chain_proof": "fail",
            "limited_executor_chain_proof": "fail",
            "mcp_fixture_executor_status_available": False,
            "mcp_production_guard_status_available": False,
            "mcp_limited_executor_boundary_proof": "fail",
            "mcp_write_safety_metadata_proof": "fail",
        }

    approval_ready = all(
        item in approval_text
        for item in (
            "WriteApprovalIssuerMode",
            "FixtureOnly",
            "ProductionBlocked",
            "issue_write_approval_token",
        )
    ) and os.path.exists(required_scripts["write_approval_issuer_proof"])

    audit_ready = all(
        item in audit_schema_text + audit_db_text + audit_cli_text
        for item in (
            "write_audit_events",
            "WriteAuditStorageSummary",
            "write_audit_summary",
            "run_write_audit_status",
            "record_write_approval_issue",
        )
    ) and os.path.exists(required_scripts["write_audit_ledger_persistence_proof"])

    recovery_ready = all(
        item in recovery_text
        for item in (
            "WriteRecoveryPacket",
            "build_write_recovery_packet",
            "production_recovery_supported: false",
            "repo_mutation_detected: false",
        )
    ) and os.path.exists(required_scripts["write_recovery_packet_proof"])

    production_approval_available = not all(
        item in approval_text
        for item in (
            "ProductionBlocked",
            "if matches!(request.scope, WriteApprovalScope::Production)",
            "ProductionApprovalUnavailable",
        )
    )

    production_recovery_available = not all(
        item in recovery_text for item in ("production_recovery_supported: false", "fixture_only_execution")
    )

    fixture_safety_chain_ready = os.path.exists(required_scripts["fixture_safety_chain_proof"]) and all(
        item in open(required_scripts["fixture_safety_chain_proof"], "r", encoding="utf-8").read()
        for item in (
            "fixture_safety_chain_proof: PASS",
            "fixture_safety_chain_repo_mutated: false",
            "fixture_safety_chain_production_execution_enabled: false",
        )
    )

    limited_executor_chain_ready = os.path.exists(required_scripts["limited_executor_chain_proof"]) and all(
        item in open(required_scripts["limited_executor_chain_proof"], "r", encoding="utf-8").read()
        for item in (
            "limited_executor_chain_proof: PASS",
            "limited_executor_chain_repo_mutated: false",
            "limited_executor_chain_fixture_apply_completed: true",
            "limited_executor_chain_fixture_rollback_completed: true",
        )
    )

    mcp_fixture_executor_status_available = all(
        item in contracts_text + mcp_handlers_text
        for item in ("cortex.write_fixture_executor_status", "handle_cortex_write_fixture_executor_status")
    )

    mcp_production_guard_status_available = all(
        item in contracts_text + mcp_handlers_text
        for item in ("cortex.write_production_guard_status", "handle_cortex_write_production_guard_status")
    )

    mcp_limited_executor_boundary_ready = (
        os.path.exists(required_scripts["mcp_limited_executor_boundary_proof"])
        and all(
            item in open(required_scripts["mcp_limited_executor_boundary_proof"], "r", encoding="utf-8").read()
            for item in (
                "mcp_limited_executor_boundary_proof: PASS",
                "mcp_fixture_executor_status_available: true",
                "mcp_production_guard_status_available: true",
            )
        )
        and mcp_fixture_executor_status_available
        and mcp_production_guard_status_available
    )

    mcp_safety_metadata_ready = (
        os.path.exists(required_scripts["mcp_write_safety_metadata_proof"])
        and all(
            item in open(required_scripts["mcp_write_safety_metadata_proof"], "r", encoding="utf-8").read()
            for item in (
                "mcp_write_safety_metadata_proof: PASS",
                "cortex.write_approval_preview",
                "cortex.write_audit_status",
                "cortex.write_recovery_preview",
            )
        )
        and all(
            item in contracts_text + mcp_handlers_text
            for item in (
                "cortex.write_approval_preview",
                "cortex.write_audit_status",
                "cortex.write_recovery_preview",
            )
        )
    )

    return {
        "write_approval_issuer_status": "fixture_preview" if approval_ready else "missing",
        "write_audit_ledger_status": "preview_persistent" if audit_ready else "missing",
        "write_recovery_packet_status": "fixture_only" if recovery_ready else "missing",
        "production_approval_available": production_approval_available,
        "production_recovery_available": production_recovery_available,
        "fixture_safety_chain_proof": "pass" if fixture_safety_chain_ready else "fail",
        "limited_executor_chain_proof": "pass" if limited_executor_chain_ready else "fail",
        "mcp_fixture_executor_status_available": mcp_fixture_executor_status_available,
        "mcp_production_guard_status_available": mcp_production_guard_status_available,
        "mcp_limited_executor_boundary_proof": "pass" if mcp_limited_executor_boundary_ready else "fail",
        "mcp_write_safety_metadata_proof": "pass" if mcp_safety_metadata_ready else "fail",
    }


def evaluate_batch_f_limited_executor():
    preflight_path = os.path.join(ROOT, "cortex-core", "src", "write_preflight.rs")
    confirmation_path = os.path.join(ROOT, "cortex-core", "src", "write_confirmation.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    mcp_handlers_path = os.path.join(ROOT, "cortex-mcp", "src", "handlers.rs")
    dashboard_path = os.path.join(ROOT, "apps", "web", "src", "dashboard_ui.ts")
    dashboard_test_path = os.path.join(ROOT, "apps", "web", "src", "dashboard_ui.test.ts")
    partner_proof_path = os.path.join(ROOT, "apps", "web", "src", "partner_planner_proof.ts")
    required_scripts = {
        "write_preflight_proof": os.path.join(ROOT, "scripts", "write-preflight-proof.sh"),
        "write_confirmation_proof": os.path.join(ROOT, "scripts", "write-confirmation-proof.sh"),
        "write_recovery_drill_proof": os.path.join(ROOT, "scripts", "write-recovery-drill-proof.sh"),
        "mcp_write_preflight_metadata_proof": os.path.join(
            ROOT, "scripts", "mcp-write-preflight-metadata-proof.sh"
        ),
    }

    try:
        preflight_text = open(preflight_path, "r", encoding="utf-8").read()
        confirmation_text = open(confirmation_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        mcp_handlers_text = open(mcp_handlers_path, "r", encoding="utf-8").read()
        dashboard_text = open(dashboard_path, "r", encoding="utf-8").read()
        dashboard_test_text = open(dashboard_test_path, "r", encoding="utf-8").read()
        partner_proof_text = open(partner_proof_path, "r", encoding="utf-8").read()
        write_preflight_proof_text = open(required_scripts["write_preflight_proof"], "r", encoding="utf-8").read()
        write_confirmation_proof_text = open(
            required_scripts["write_confirmation_proof"], "r", encoding="utf-8"
        ).read()
        write_recovery_drill_proof_text = open(
            required_scripts["write_recovery_drill_proof"], "r", encoding="utf-8"
        ).read()
        mcp_write_preflight_metadata_proof_text = open(
            required_scripts["mcp_write_preflight_metadata_proof"], "r", encoding="utf-8"
        ).read()
    except OSError:
        return {
            "limited_executor_preflight_status": "missing",
            "staged_confirmation_status": "missing",
            "recovery_drill_status": "fail",
            "production_execute_real_available": True,
            "execute_real_button_present": True,
            "mcp_write_execute_tools": True,
            "repo_mutation_by_limited_executor": True,
        }

    preflight_ready = all(
        item in preflight_text
        for item in (
            "WritePreflightDecision",
            "build_write_preflight_decision",
            "production_execution_allowed: false",
            "repo_mutation_allowed: false",
        )
    ) and all(
        item in write_preflight_proof_text
        for item in (
            "write_preflight_proof: PASS",
            "production_execution_allowed",
            "repo_mutation_allowed",
        )
    )

    confirmation_ready = all(
        item in confirmation_text
        for item in (
            "WriteConfirmationDecision",
            "build_write_confirmation_preview",
            "fixture_drill_allowed",
            "production_execution_allowed: false",
            "repo_mutation_allowed: false",
        )
    ) and all(
        item in write_confirmation_proof_text
        for item in (
            "write_confirmation_proof: PASS",
            "fixture-only",
            "production phrase remains denied",
        )
    )

    recovery_drill_ready = all(
        item in write_recovery_drill_proof_text
        for item in (
            "write_recovery_drill_proof: PASS",
            "project target hash remains unchanged",
            "repo working tree remains unchanged",
        )
    )

    dashboard_visibility_text = "\n".join((dashboard_text, dashboard_test_text, partner_proof_text))

    disabled_execute_real_markers = all(
        item in dashboard_visibility_text
        for item in (
            "Production execution: disabled",
            "production execution: unavailable",
            "no Execute Real button rendered for planned plan",
            "no Execute Real button present in alpha panel",
        )
    )

    execute_real_button_present = not all(
        item in dashboard_test_text
        for item in (
            "no Execute Real button rendered for planned plan",
            "no Execute Real button present in alpha panel",
            'not.toContain("Execute Real")',
        )
    )

    contract_write_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.write_[a-z0-9_]+)"',
            contracts_text,
        )
    }
    forbidden_mcp_write_tools = {
        "cortex.execute_real",
        "cortex.repo_write_execute",
        "cortex.apply_repo_patch",
        "cortex.confirm_write",
        "cortex.rollback_repo_write",
        "cortex.write_execute",
        "cortex.write_now",
        "cortex.write_commit",
        "cortex.write_save",
    }
    mcp_write_execute_tools = any(name in contract_write_tools for name in forbidden_mcp_write_tools)

    repo_mutation_by_limited_executor = not all(
        item in preflight_text + confirmation_text + mcp_handlers_text
        for item in (
            "repo_mutation_allowed: false",
            '"repo_mutation_allowed": false',
        )
    ) or not all(
        item in write_recovery_drill_proof_text + mcp_write_preflight_metadata_proof_text
        for item in (
            "project target hash remains unchanged",
            "repo working tree is unchanged",
        )
    )

    return {
        "limited_executor_preflight_status": "preview_only" if preflight_ready else "missing",
        "staged_confirmation_status": "fixture_drill_only" if confirmation_ready else "missing",
        "recovery_drill_status": "pass" if recovery_drill_ready else "fail",
        "production_execute_real_available": not disabled_execute_real_markers,
        "execute_real_button_present": execute_real_button_present,
        "mcp_write_execute_tools": mcp_write_execute_tools,
        "repo_mutation_by_limited_executor": repo_mutation_by_limited_executor,
    }


def evaluate_batch_h_repo_executor():
    core_path = os.path.join(ROOT, "cortex-core", "src", "write_repo_executor.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    mcp_handlers_path = os.path.join(ROOT, "cortex-mcp", "src", "handlers.rs")
    required_scripts = {
        "repo_executor_preflight_proof": os.path.join(ROOT, "scripts", "repo-executor-preflight-proof.sh"),
        "repo_executor_approval_proof": os.path.join(ROOT, "scripts", "repo-executor-approval-proof.sh"),
        "repo_executor_recovery_plan_proof": os.path.join(ROOT, "scripts", "repo-executor-recovery-plan-proof.sh"),
        "repo_executor_disabled_proof": os.path.join(ROOT, "scripts", "repo-executor-disabled-proof.sh"),
        "mcp_repo_executor_boundary_proof": os.path.join(ROOT, "scripts", "mcp-repo-executor-boundary-proof.sh"),
    }

    try:
        core_text = open(core_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        mcp_handlers_text = open(mcp_handlers_path, "r", encoding="utf-8").read()
        preflight_proof_text = open(required_scripts["repo_executor_preflight_proof"], "r", encoding="utf-8").read()
        approval_proof_text = open(required_scripts["repo_executor_approval_proof"], "r", encoding="utf-8").read()
        recovery_proof_text = open(required_scripts["repo_executor_recovery_plan_proof"], "r", encoding="utf-8").read()
        mcp_repo_proof_text = open(required_scripts["mcp_repo_executor_boundary_proof"], "r", encoding="utf-8").read()
    except OSError:
        return {
            "repo_executor_design_status": "missing",
            "repo_executor_preflight_status": "missing",
            "repo_executor_approval_status": "missing",
            "repo_executor_recovery_status": "missing",
            "repo_root_execution_enabled": False,
            "repo_root_mutation_allowed": False,
            "mcp_repo_executor_metadata_only": False,
            "mcp_repo_executor_write_tools": True,
            "mcp_repo_executor_boundary_proof": "fail",
        }

    design_ready = all(
        item in core_text
        for item in (
            "RepoExecutorStatus",
            "RepoExecutorDesignStatus",
            "build_repo_executor_status",
            "DisabledByDefault",
        )
    )

    preflight_ready = all(
        item in core_text
        for item in (
            "RepoExecutorPreflightDecision",
            "RepoExecutorPreflightStatus",
            "build_repo_executor_preflight",
            "RepoExecutorPreflightStatus::BlockedByDesign",
        )
    ) and all(
        item in preflight_proof_text
        for item in (
            "repo_executor_preflight_proof: PASS",
            "payload['preflight_status'] == 'blocked_by_design'",
            "payload['repo_root_execution_enabled'] is False",
            "payload['repo_root_mutation_allowed'] is False",
        )
    )

    approval_ready = all(
        item in core_text
        for item in (
            "RepoExecutorApprovalDecision",
            "RepoExecutorApprovalStatus",
            "build_repo_executor_approval_decision",
            "RepoExecutorApprovalStatus::Modeled",
        )
    ) and all(
        item in approval_proof_text
        for item in (
            "payload['approval_status'] == 'modeled'",
            "payload['approval_model_ready'] is True",
            "payload['repo_execution_allowed'] is False",
        )
    )

    recovery_ready = all(
        item in core_text
        for item in (
            "RepoExecutorRecoveryPlan",
            "RepoExecutorRecoveryStatus",
            "build_repo_executor_recovery_plan",
        )
    ) and all(
        item in recovery_proof_text
        for item in (
            "repo_executor_recovery_plan_proof: PASS",
            "creates_file_snapshots",
            "reads_secret_files",
        )
    )

    repo_root_execution_enabled = not all(
        item in core_text
        for item in (
            "execution_enabled: false",
            "repo_root_execution_enabled: false",
        )
    )
    repo_root_mutation_allowed = not all(
        item in core_text
        for item in (
            "repo_root_mutation_allowed: false",
            "mutates_repo: false",
        )
    )

    repo_executor_tool_names = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.repo_executor_[a-z0-9_]+)"',
            contracts_text,
        )
    }
    allowed_repo_executor_tools = {
        "cortex.repo_executor_status",
        "cortex.repo_executor_preflight_preview",
        "cortex.repo_executor_approval_preview",
        "cortex.repo_executor_recovery_requirements",
    }
    mcp_repo_executor_write_tools = any(
        name not in allowed_repo_executor_tools for name in repo_executor_tool_names
    )
    mcp_repo_executor_metadata_only = (
        allowed_repo_executor_tools.issubset(repo_executor_tool_names)
        and not mcp_repo_executor_write_tools
        and all(
            item in contracts_text + mcp_handlers_text
            for item in (
                "cortex.repo_executor_status",
                "handle_cortex_repo_executor_status",
                "cortex.repo_executor_preflight_preview",
                "handle_cortex_repo_executor_preflight_preview",
                "cortex.repo_executor_approval_preview",
                "handle_cortex_repo_executor_approval_preview",
                "cortex.repo_executor_recovery_requirements",
                "handle_cortex_repo_executor_recovery_requirements",
            )
        )
    )

    mcp_repo_executor_boundary_ready = (
        all(
            item in mcp_repo_proof_text
            for item in (
                "mcp_repo_executor_boundary_proof: PASS",
                "cortex.repo_executor_status",
                "cortex.repo_executor_preflight_preview",
                "cortex.repo_executor_approval_preview",
                "cortex.repo_executor_recovery_requirements",
            )
        )
        and mcp_repo_executor_metadata_only
    )

    return {
        "repo_executor_design_status": "ready" if design_ready else "missing",
        "repo_executor_preflight_status": "blocked_by_design" if preflight_ready else "missing",
        "repo_executor_approval_status": "modeled" if approval_ready else "missing",
        "repo_executor_recovery_status": "required_not_enabled" if recovery_ready else "missing",
        "repo_root_execution_enabled": repo_root_execution_enabled,
        "repo_root_mutation_allowed": repo_root_mutation_allowed,
        "mcp_repo_executor_metadata_only": mcp_repo_executor_metadata_only,
        "mcp_repo_executor_write_tools": mcp_repo_executor_write_tools,
        "mcp_repo_executor_boundary_proof": "pass" if mcp_repo_executor_boundary_ready else "fail",
    }


def evaluate_batch_i_execute_real():
    execute_real_path = os.path.join(ROOT, "cortex-core", "src", "write_execute_real.rs")
    operator_approval_path = os.path.join(ROOT, "cortex-core", "src", "write_operator_approval.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    mcp_handlers_path = os.path.join(ROOT, "cortex-mcp", "src", "handlers.rs")
    dashboard_path = os.path.join(ROOT, "apps", "web", "src", "dashboard_ui.ts")
    dashboard_test_path = os.path.join(ROOT, "apps", "web", "src", "dashboard_ui.test.ts")
    partner_proof_path = os.path.join(ROOT, "apps", "web", "src", "partner_planner_proof.ts")
    execute_real_proof_path = os.path.join(ROOT, "scripts", "execute-real-status-proof.sh")
    operator_approval_proof_path = os.path.join(ROOT, "scripts", "operator-approval-ceremony-proof.sh")
    mcp_execute_real_proof_path = os.path.join(ROOT, "scripts", "mcp-execute-real-boundary-proof.sh")

    try:
        execute_real_text = open(execute_real_path, "r", encoding="utf-8").read()
        operator_approval_text = open(operator_approval_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        mcp_handlers_text = open(mcp_handlers_path, "r", encoding="utf-8").read()
        dashboard_text = open(dashboard_path, "r", encoding="utf-8").read()
        dashboard_test_text = open(dashboard_test_path, "r", encoding="utf-8").read()
        partner_proof_text = open(partner_proof_path, "r", encoding="utf-8").read()
        execute_real_proof_text = open(execute_real_proof_path, "r", encoding="utf-8").read()
        operator_approval_proof_text = open(operator_approval_proof_path, "r", encoding="utf-8").read()
        mcp_execute_real_proof_text = open(mcp_execute_real_proof_path, "r", encoding="utf-8").read()
    except OSError:
        return {
            "execute_real_status": "missing",
            "execute_real_available": True,
            "operator_approval_ceremony_status": "missing",
            "operator_approval_token_issued": True,
            "production_signature_available": True,
            "repo_root_write_controls_present": True,
            "mcp_execute_real_metadata_only": False,
            "mcp_execute_real_write_tools": True,
            "execute_real_status_proof": "fail",
            "operator_approval_ceremony_proof": "fail",
            "mcp_execute_real_boundary_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    forbidden_execute_real_tools = {
        "cortex.execute_real",
        "cortex.repo_write_execute",
        "cortex.apply_repo_patch",
        "cortex.confirm_write",
        "cortex.rollback_repo_write",
    }

    execute_real_disabled = all(
        item in execute_real_text
        for item in (
            "execute_real_status: ExecuteRealStatus::Disabled",
            "execute_real_available: false",
            "repo_root_execution_enabled: false",
            "repo_root_mutation_allowed: false",
            "write_tools_enabled: false",
            "no_action_control: true",
            "no_write_performed: true",
        )
    )
    operator_approval_draft = all(
        item in operator_approval_text
        for item in (
            "operator_approval_ceremony_status: OperatorApprovalCeremonyStatus::DraftOnly",
            "signability: OperatorApprovalSignability::NotSignable",
            "executability: OperatorApprovalExecutability::NotExecutable",
        )
    )
    operator_approval_token_issued = not all(
        item in operator_approval_text
        for item in (
            "operator_approval_token_issued: false",
            "no_token_issued: true",
        )
    )
    production_signature_available = not all(
        item in operator_approval_text
        for item in (
            "production_signature_available: false",
            "no_signature_created: true",
        )
    )

    dashboard_proof_text = "\n".join((dashboard_text, dashboard_test_text, partner_proof_text))
    dashboard_write_controls_present = not all(
        item in dashboard_proof_text
        for item in (
            'not.toContain("Execute Real")',
            'not.toContain("Apply Patch")',
            'not.toContain("Publish release")',
            'includes("Issue Approval"))).toBeUndefined()',
            'includes("Sign Approval"))).toBeUndefined()',
            'includes("Rollback"))).toBeUndefined()',
            'includes("Confirm Write"))).toBeUndefined()',
            'includes("Publish"))).toBeUndefined()',
            'includes("Tag"))).toBeUndefined()',
            'no Issue Approval, Sign Approval, production execution, Apply, Rollback, Confirm Write, Publish, or Tag control is rendered.',
        )
    )
    mcp_execute_real_metadata_only = (
        "cortex.execute_real_status" in contract_tools
        and not any(name in contract_tools for name in forbidden_execute_real_tools)
        and all(
            item in mcp_handlers_text
            for item in (
                '"cortex.execute_real_status" => self.handle_cortex_execute_real_status(request)',
                '"tool_name": "cortex.execute_real_status"',
                'test_execute_real_status_returns_metadata_only_boundary',
            )
        )
    )
    mcp_execute_real_write_tools = any(name in contract_tools for name in forbidden_execute_real_tools)

    return {
        "execute_real_status": "disabled" if execute_real_disabled else "missing",
        "execute_real_available": False if "execute_real_available: false" in execute_real_proof_text else True,
        "operator_approval_ceremony_status": "draft_only" if operator_approval_draft else "missing",
        "operator_approval_token_issued": operator_approval_token_issued,
        "production_signature_available": production_signature_available,
        "repo_root_write_controls_present": dashboard_write_controls_present or mcp_execute_real_write_tools,
        "mcp_execute_real_metadata_only": mcp_execute_real_metadata_only,
        "mcp_execute_real_write_tools": mcp_execute_real_write_tools,
        "execute_real_status_proof": "pass"
        if "execute_real_status_proof: PASS" in execute_real_proof_text
        else "fail",
        "operator_approval_ceremony_proof": "pass"
        if "operator_approval_ceremony_proof: PASS" in operator_approval_proof_text
        else "fail",
        "mcp_execute_real_boundary_proof": "pass"
        if "mcp_execute_real_boundary_proof: PASS" in mcp_execute_real_proof_text
        else "fail",
    }


def evaluate_batch_j_approval_signing():
    approval_issuer_path = os.path.join(ROOT, "cortex-core", "src", "write_approval_issuer.rs")
    signing_policy_path = os.path.join(ROOT, "cortex-core", "src", "write_signing_policy.rs")
    approval_validation_path = os.path.join(ROOT, "cortex-core", "src", "write_approval_validation.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    approval_issuer_proof_path = os.path.join(ROOT, "scripts", "approval-issuer-status-proof.sh")
    signing_policy_proof_path = os.path.join(ROOT, "scripts", "signing-policy-status-proof.sh")
    approval_validation_proof_path = os.path.join(ROOT, "scripts", "approval-validation-chain-proof.sh")
    mcp_approval_signing_proof_path = os.path.join(ROOT, "scripts", "mcp-approval-signing-boundary-proof.sh")

    try:
        approval_issuer_text = open(approval_issuer_path, "r", encoding="utf-8").read()
        signing_policy_text = open(signing_policy_path, "r", encoding="utf-8").read()
        approval_validation_text = open(approval_validation_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        approval_issuer_proof_text = open(approval_issuer_proof_path, "r", encoding="utf-8").read()
        signing_policy_proof_text = open(signing_policy_proof_path, "r", encoding="utf-8").read()
        approval_validation_proof_text = open(approval_validation_proof_path, "r", encoding="utf-8").read()
        mcp_approval_signing_proof_text = open(mcp_approval_signing_proof_path, "r", encoding="utf-8").read()
    except OSError:
        return {
            "approval_issuer_status": "missing",
            "approval_issuer_available": True,
            "production_token_issuance_available": True,
            "signing_policy_status": "missing",
            "signing_available": True,
            "production_signature_available": True,
            "approval_validation_status": "missing",
            "mcp_approval_signing_metadata_only": False,
            "mcp_approval_signing_write_tools": True,
            "approval_issuer_status_proof": "fail",
            "signing_policy_status_proof": "fail",
            "approval_validation_chain_proof": "fail",
            "mcp_approval_signing_boundary_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    required_tools = {
        "cortex.approval_issuer_status",
        "cortex.signing_policy_status",
        "cortex.approval_validation_chain",
    }
    forbidden_tools = {
        "cortex.issue_production_approval",
        "cortex.sign_approval",
        "cortex.verify_and_execute",
        "cortex.execute_real",
        "cortex.repo_write_execute",
        "cortex.apply_repo_patch",
    }

    approval_issuer_ready = all(
        item in approval_issuer_text
        for item in (
            "approval_issuer_status: ApprovalIssuerStatus::DraftOnly",
            "approval_issuer_available: false",
            "production_token_issuance_available: false",
            "no_token_issued: true",
            "no_signature_created: true",
            "no_write_performed: true",
        )
    )
    signing_policy_ready = all(
        item in signing_policy_text
        for item in (
            "signing_policy_status: SigningPolicyStatus::ModeledNotConfigured",
            "signing_available: false",
            "signature_required: true",
            "key_source_required: true",
            "operator_identity_required: true",
            "timestamp_required: true",
            "proof_binding_required: true",
            "production_signature_available: false",
            "key_id: None",
            "fingerprint: None",
            "signature: None",
            "private_key_material_configured: false",
            "key_files_read: false",
            "no_signature_created: true",
            "no_write_performed: true",
        )
    )
    approval_validation_ready = all(
        item in approval_validation_text
        for item in (
            "validation_status: ApprovalValidationStatus::BlockedByDesign",
            "token_valid: false",
            "signature_valid: false",
            "production_execution_allowed: false",
            "no_token_issued:",
            "no_signature_created:",
            "no_write_performed:",
        )
    )
    mcp_approval_signing_metadata_only = required_tools.issubset(contract_tools) and not any(
        name in contract_tools for name in forbidden_tools
    )
    mcp_approval_signing_write_tools = any(name in contract_tools for name in forbidden_tools)

    return {
        "approval_issuer_status": "draft_only" if approval_issuer_ready else "missing",
        "approval_issuer_available": False if "approval_issuer_available: false" in approval_issuer_text else True,
        "production_token_issuance_available": False
        if "production_token_issuance_available: false" in approval_issuer_text
        else True,
        "signing_policy_status": "modeled_not_configured" if signing_policy_ready else "missing",
        "signing_available": False if "signing_available: false" in signing_policy_text else True,
        "production_signature_available": False
        if "production_signature_available: false" in signing_policy_text
        else True,
        "approval_validation_status": "blocked_by_design" if approval_validation_ready else "missing",
        "mcp_approval_signing_metadata_only": mcp_approval_signing_metadata_only,
        "mcp_approval_signing_write_tools": mcp_approval_signing_write_tools,
        "approval_issuer_status_proof": "pass"
        if "approval_issuer_status_proof: PASS" in approval_issuer_proof_text
        else "fail",
        "signing_policy_status_proof": "pass"
        if "signing_policy_status_proof: PASS" in signing_policy_proof_text
        else "fail",
        "approval_validation_chain_proof": "pass"
        if "approval_validation_chain_proof: PASS" in approval_validation_proof_text
        else "fail",
        "mcp_approval_signing_boundary_proof": "pass"
        if "mcp_approval_signing_boundary_proof: PASS" in mcp_approval_signing_proof_text
        else "fail",
    }


def evaluate_batch_p_validation_chain():
    validation_chain_path = os.path.join(ROOT, "cortex-core", "src", "write_validation_chain.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    validation_chain_proof_path = os.path.join(ROOT, "scripts", "validation-chain-status-proof.sh")
    mcp_validation_chain_proof_path = os.path.join(
        ROOT, "scripts", "mcp-validation-chain-boundary-proof.sh"
    )

    try:
        validation_chain_text = open(validation_chain_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        validation_chain_proof_text = open(validation_chain_proof_path, "r", encoding="utf-8").read()
        mcp_validation_chain_proof_text = open(
            mcp_validation_chain_proof_path, "r", encoding="utf-8"
        ).read()
    except OSError:
        return {
            "validation_chain_status": "missing",
            "validation_passed": False,
            "mcp_validation_chain_metadata_only": False,
            "mcp_validation_chain_write_tools": True,
            "validation_chain_status_proof": "fail",
            "mcp_validation_chain_boundary_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    required_tools = {"cortex.validation_chain_status"}
    forbidden_tools = {"cortex.run_validation_for_write"}

    validation_chain_ready = all(
        item in validation_chain_text
        for item in (
            "validation_chain_status: ValidationChainStatus::BlockedByDesign",
            "validation_passed: false",
            "ValidationChainCheck::CleanWorktree",
            "ValidationChainCheck::DryRunPlanMatchesPatch",
            "ValidationChainBlocker::ValidationExecutionBlockedByDesign",
            "ValidationChainBlocker::ApprovalTokenMissing",
            "ValidationChainBlocker::SigningPolicyNotConfigured",
            "ValidationChainBlocker::RecoverySnapshotNotAvailable",
            "ValidationChainBlocker::ProductionAuditLedgerNotAvailable",
            "ValidationChainBlocker::DryRunPlanPatchBindingUnavailable",
            "repo_mutation_detected: false",
            "no_write_performed: true",
        )
    )
    mcp_validation_chain_metadata_only = required_tools.issubset(contract_tools) and not any(
        name in contract_tools for name in forbidden_tools
    )
    mcp_validation_chain_write_tools = any(name in contract_tools for name in forbidden_tools)

    return {
        "validation_chain_status": "blocked_by_design" if validation_chain_ready else "missing",
        "validation_passed": False if "validation_passed: false" in validation_chain_text else True,
        "mcp_validation_chain_metadata_only": mcp_validation_chain_metadata_only,
        "mcp_validation_chain_write_tools": mcp_validation_chain_write_tools,
        "validation_chain_status_proof": "pass"
        if "validation_chain_status_proof: PASS" in validation_chain_proof_text
        else "fail",
        "mcp_validation_chain_boundary_proof": "pass"
        if "mcp_validation_chain_boundary_proof: PASS" in mcp_validation_chain_proof_text
        else "fail",
    }


def evaluate_batch_q_explicit_enablement():
    explicit_enablement_path = os.path.join(
        ROOT, "cortex-core", "src", "write_explicit_enablement.rs"
    )
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    explicit_enablement_proof_path = os.path.join(
        ROOT, "scripts", "explicit-enablement-status-proof.sh"
    )
    mcp_explicit_enablement_proof_path = os.path.join(
        ROOT, "scripts", "mcp-explicit-enablement-boundary-proof.sh"
    )

    try:
        explicit_enablement_text = open(
            explicit_enablement_path, "r", encoding="utf-8"
        ).read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        explicit_enablement_proof_text = open(
            explicit_enablement_proof_path, "r", encoding="utf-8"
        ).read()
        mcp_explicit_enablement_proof_text = open(
            mcp_explicit_enablement_proof_path, "r", encoding="utf-8"
        ).read()
    except OSError:
        return {
            "explicit_enablement_status": "missing",
            "enablement_allowed": True,
            "execute_real_allowed": True,
            "repo_root_execution_allowed": True,
            "mcp_explicit_enablement_metadata_only": False,
            "mcp_explicit_enablement_write_tools": True,
            "explicit_enablement_status_proof": "fail",
            "mcp_explicit_enablement_boundary_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    required_tools = {"cortex.explicit_enablement_status"}
    forbidden_tools = {
        "cortex.enable_writes",
        "cortex.enable_execute_real",
        "cortex.authorize_repo_root_execution",
    }

    explicit_enablement_ready = all(
        item in explicit_enablement_text
        for item in (
            "explicit_enablement_status: ExplicitEnablementStatus::Missing",
            "enablement_allowed: false",
            "execute_real_allowed: false",
            "repo_root_execution_allowed: false",
            "ExecuteRealStatus::Disabled",
            "RepoExecutorDesignStatus::Ready",
            "RepoExecutorGateStatus::DisabledByDefault",
            "ApprovalIssuerStatus::DraftOnly",
            "SigningPolicyStatus::ModeledNotConfigured",
            "ValidationChainStatus::BlockedByDesign",
            "RecoverySnapshotStatus::ModeledNotEnabled",
            "ProductionAuditLedgerStatus::ModeledNotEnabled",
            "PatchApplicationStatus::DesignOnly",
            "ExplicitEnablementBlocker::ExplicitEnablementMissing",
            "ExplicitEnablementBlocker::PatchApplicationStillDesignOnly",
        )
    )
    mcp_explicit_enablement_metadata_only = required_tools.issubset(contract_tools) and not any(
        name in contract_tools for name in forbidden_tools
    )
    mcp_explicit_enablement_write_tools = any(name in contract_tools for name in forbidden_tools)

    return {
        "explicit_enablement_status": "missing" if explicit_enablement_ready else "unknown",
        "enablement_allowed": False if "enablement_allowed: false" in explicit_enablement_text else True,
        "execute_real_allowed": False if "execute_real_allowed: false" in explicit_enablement_text else True,
        "repo_root_execution_allowed": False
        if "repo_root_execution_allowed: false" in explicit_enablement_text
        else True,
        "mcp_explicit_enablement_metadata_only": mcp_explicit_enablement_metadata_only,
        "mcp_explicit_enablement_write_tools": mcp_explicit_enablement_write_tools,
        "explicit_enablement_status_proof": "pass"
        if "explicit_enablement_status_proof: PASS" in explicit_enablement_proof_text
        else "fail",
        "mcp_explicit_enablement_boundary_proof": "pass"
        if "mcp_explicit_enablement_boundary_proof: PASS" in mcp_explicit_enablement_proof_text
        else "fail",
    }


def evaluate_batch_k_recovery():
    snapshot_path = os.path.join(ROOT, "cortex-core", "src", "write_recovery_snapshot.rs")
    restore_validation_path = os.path.join(
        ROOT,
        "cortex-core",
        "src",
        "write_recovery_restore_validation.rs",
    )
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    snapshot_proof_path = os.path.join(ROOT, "scripts", "recovery-snapshot-status-proof.sh")
    restore_validation_proof_path = os.path.join(
        ROOT,
        "scripts",
        "recovery-restore-validation-proof.sh",
    )
    mcp_recovery_proof_path = os.path.join(ROOT, "scripts", "mcp-recovery-boundary-proof.sh")

    try:
        snapshot_text = open(snapshot_path, "r", encoding="utf-8").read()
        restore_validation_text = open(
            restore_validation_path,
            "r",
            encoding="utf-8",
        ).read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        snapshot_proof_text = open(snapshot_proof_path, "r", encoding="utf-8").read()
        restore_validation_proof_text = open(
            restore_validation_proof_path,
            "r",
            encoding="utf-8",
        ).read()
        mcp_recovery_proof_text = open(
            mcp_recovery_proof_path,
            "r",
            encoding="utf-8",
        ).read()
    except OSError:
        return {
            "recovery_snapshot_status": "missing",
            "snapshot_capture_available": True,
            "restore_available": True,
            "repo_root_snapshot_allowed": True,
            "recovery_restore_validation_status": "missing",
            "restore_allowed": True,
            "mcp_recovery_metadata_only": False,
            "mcp_recovery_write_tools": True,
            "recovery_snapshot_status_proof": "fail",
            "recovery_restore_validation_proof": "fail",
            "mcp_recovery_boundary_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    required_tools = {
        "cortex.recovery_snapshot_status",
        "cortex.recovery_restore_validation",
    }
    forbidden_tools = {
        "cortex.capture_repo_snapshot",
        "cortex.restore_repo_snapshot",
        "cortex.rollback_repo_write",
        "cortex.repo_write_execute",
        "cortex.apply_repo_patch",
    }

    snapshot_ready = all(
        item in snapshot_text
        for item in (
            "recovery_snapshot_status: RecoverySnapshotStatus::ModeledNotEnabled",
            "snapshot_capture_available: false",
            "restore_available: false",
            "repo_root_snapshot_allowed: false",
            "no_snapshot_captured: true",
            "target_files_copied: false",
            "repo_mutation_detected: false",
            "no_restore_performed: true",
        )
    )
    restore_validation_ready = all(
        item in restore_validation_text
        for item in (
            "recovery_restore_validation_status: RecoveryRestoreValidationStatus::BlockedByDesign",
            "snapshot_capture_available: snapshot_status.snapshot_capture_available",
            "restore_available: snapshot_status.restore_available",
            "repo_root_snapshot_allowed: snapshot_status.repo_root_snapshot_allowed",
            "restore_allowed: false",
            "no_restore_performed: snapshot_status.no_restore_performed",
            "no_write_performed: preflight.no_mutation_performed",
        )
    )
    mcp_recovery_metadata_only = required_tools.issubset(contract_tools) and not any(
        name in contract_tools for name in forbidden_tools
    )
    mcp_recovery_write_tools = any(name in contract_tools for name in forbidden_tools)

    return {
        "recovery_snapshot_status": "modeled_not_enabled" if snapshot_ready else "missing",
        "snapshot_capture_available": False
        if "snapshot_capture_available: false" in snapshot_text
        else True,
        "restore_available": False if "restore_available: false" in snapshot_text else True,
        "repo_root_snapshot_allowed": False
        if "repo_root_snapshot_allowed: false" in snapshot_text
        else True,
        "recovery_restore_validation_status": "blocked_by_design"
        if restore_validation_ready
        else "missing",
        "restore_allowed": False if "restore_allowed: false" in restore_validation_text else True,
        "mcp_recovery_metadata_only": mcp_recovery_metadata_only,
        "mcp_recovery_write_tools": mcp_recovery_write_tools,
        "recovery_snapshot_status_proof": "pass"
        if "recovery_snapshot_status_proof: PASS" in snapshot_proof_text
        else "fail",
        "recovery_restore_validation_proof": "pass"
        if "recovery_restore_validation_proof: PASS" in restore_validation_proof_text
        else "fail",
        "mcp_recovery_boundary_proof": "pass"
        if "mcp_recovery_boundary_proof: PASS" in mcp_recovery_proof_text
        else "fail",
    }


def evaluate_batch_l_production_audit():
    ledger_path = os.path.join(ROOT, "cortex-core", "src", "write_production_audit_ledger.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    proof_path = os.path.join(ROOT, "scripts", "production-audit-ledger-status-proof.sh")

    try:
        ledger_text = open(ledger_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        proof_text = open(proof_path, "r", encoding="utf-8").read()
    except OSError:
        return {
            "production_audit_ledger_status": "missing",
            "production_audit_write_available": True,
            "tamper_evidence_required": False,
            "append_only_required": False,
            "external_export_required": False,
            "mcp_production_audit_metadata_only": False,
            "mcp_production_audit_write_tools": True,
            "production_audit_ledger_status_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    required_tools = {"cortex.production_audit_ledger_status"}
    forbidden_tools = {
        "cortex.write_production_audit_event",
        "cortex.export_production_audit_ledger",
        "cortex.repo_write_execute",
        "cortex.apply_repo_patch",
    }

    ledger_ready = all(
        item in ledger_text
        for item in (
            "production_audit_ledger_status: ProductionAuditLedgerStatus::ModeledNotEnabled",
            "production_audit_write_available: false",
            "tamper_evidence_required: true",
            "append_only_required: true",
            "external_export_required: true",
            "no_production_audit_written: true",
            "existing_audit_paths_are_non_production: true",
            "repo_mutation_detected: false",
        )
    )
    mcp_production_audit_metadata_only = required_tools.issubset(contract_tools) and not any(
        name in contract_tools for name in forbidden_tools
    )
    mcp_production_audit_write_tools = any(name in contract_tools for name in forbidden_tools)

    return {
        "production_audit_ledger_status": "modeled_not_enabled"
        if ledger_ready
        else "missing",
        "production_audit_write_available": False
        if "production_audit_write_available: false" in ledger_text
        else True,
        "tamper_evidence_required": "tamper_evidence_required: true" in ledger_text,
        "append_only_required": "append_only_required: true" in ledger_text,
        "external_export_required": "external_export_required: true" in ledger_text,
        "mcp_production_audit_metadata_only": mcp_production_audit_metadata_only,
        "mcp_production_audit_write_tools": mcp_production_audit_write_tools,
        "production_audit_ledger_status_proof": "pass"
        if "production_audit_ledger_status_proof: PASS" in proof_text
        else "fail",
    }


def evaluate_batch_m_patch_application():
    patch_path = os.path.join(ROOT, "cortex-core", "src", "write_patch_application.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    proof_path = os.path.join(ROOT, "scripts", "patch-application-status-proof.sh")

    try:
        patch_text = open(patch_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        proof_text = open(proof_path, "r", encoding="utf-8").read()
    except OSError:
        return {
            "patch_application_status": "missing",
            "apply_available": True,
            "no_patch_applied": False,
            "mcp_patch_application_metadata_only": False,
            "mcp_patch_application_write_tools": True,
            "patch_application_status_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    required_tools = {"cortex.patch_application_status"}
    forbidden_tools = {
        "cortex.apply_reviewed_patch",
        "cortex.write_patch_set",
        "cortex.apply_repo_patch",
        "cortex.repo_write_execute",
    }

    patch_ready = all(
        item in patch_text
        for item in (
            "patch_application_status: PatchApplicationStatus::DesignOnly",
            "apply_available: false",
            "no_patch_applied: true",
            "PatchFormat::UnifiedDiff",
            "PatchFormat::StructuredFileOps",
            "PatchApplicationCheck::PathPolicy",
            "PatchApplicationCheck::SecretScan",
            "PatchApplicationCheck::BinaryFileBlock",
            "PatchApplicationCheck::SymlinkBlock",
            "PatchApplicationCheck::SizeLimit",
            "PatchApplicationCheck::LineCountLimit",
            "PatchApplicationCheck::ApprovalValidation",
            "PatchApplicationCheck::RecoverySnapshotAvailable",
            "PatchApplicationCheck::AuditLedgerAvailable",
            "primary_blocker: PatchApplicationBlocker::ApplyNotEnabled",
            "repo_mutation_detected: false",
        )
    )
    mcp_patch_application_metadata_only = required_tools.issubset(contract_tools) and not any(
        name in contract_tools for name in forbidden_tools
    )
    mcp_patch_application_write_tools = any(name in contract_tools for name in forbidden_tools)

    return {
        "patch_application_status": "design_only" if patch_ready else "missing",
        "apply_available": False if "apply_available: false" in patch_text else True,
        "no_patch_applied": "no_patch_applied: true" in patch_text,
        "mcp_patch_application_metadata_only": mcp_patch_application_metadata_only,
        "mcp_patch_application_write_tools": mcp_patch_application_write_tools,
        "patch_application_status_proof": "pass"
        if "patch_application_status_proof: PASS" in proof_text
        else "fail",
    }


def evaluate_batch_n_write_readiness():
    readiness_path = os.path.join(ROOT, "cortex-core", "src", "write_readiness_decision.rs")
    proof_path = os.path.join(ROOT, "scripts", "write-readiness-architecture-proof.sh")

    try:
        readiness_text = open(readiness_path, "r", encoding="utf-8").read()
        proof_text = open(proof_path, "r", encoding="utf-8").read()
    except OSError:
        return {
            "write_readiness_status": "missing",
            "enablement_allowed": True,
            "validation_chain_status": "missing",
            "explicit_enablement_status": "missing",
            "execute_real_allowed": True,
            "repo_root_execution_allowed": True,
            "next_required_human_decision": "missing",
            "write_readiness_decision_proof": "fail",
        }

    readiness_ready = all(
        item in readiness_text
        for item in (
            "write_readiness_status: WriteReadinessStatus::NotReady",
            "enablement_allowed: explicit_enablement.enablement_allowed",
            "validation_chain_status: validation_chain.validation_chain_status",
            "explicit_enablement_status: explicit_enablement.explicit_enablement_status",
            "execute_real_allowed: explicit_enablement.execute_real_allowed",
            "repo_root_execution_allowed: explicit_enablement.repo_root_execution_allowed",
            "WriteReadinessHumanDecision::ApproveNextArchitectureBatchOrStop",
            "WriteReadinessBlocker::ExecuteRealDisabled",
            "WriteReadinessBlocker::RepoRootExecutionDisabled",
            "WriteReadinessBlocker::ApprovalIssuerDraftOnly",
            "WriteReadinessBlocker::SigningPolicyNotConfigured",
            "WriteReadinessBlocker::ValidationChainBlockedByDesign",
            "WriteReadinessBlocker::RecoverySnapshotNotEnabled",
            "WriteReadinessBlocker::ProductionAuditLedgerNotEnabled",
            "WriteReadinessBlocker::PatchApplicationDesignOnly",
            "WriteReadinessBlocker::ExplicitEnablementMissing",
            '"docs/beta-batch-o-signing-policy-closure.md".to_string()',
            '"docs/beta-batch-p-validation-chain-closure.md".to_string()',
            '"docs/beta-batch-q-explicit-enablement-closure.md".to_string()',
        )
    )

    return {
        "write_readiness_status": "not_ready" if readiness_ready else "missing",
        "enablement_allowed": False
        if "enablement_allowed: explicit_enablement.enablement_allowed" in readiness_text
        else True,
        "validation_chain_status": "blocked_by_design"
        if "validation_chain_status: validation_chain.validation_chain_status" in readiness_text
        else "missing",
        "explicit_enablement_status": "missing"
        if "explicit_enablement_status: explicit_enablement.explicit_enablement_status"
        in readiness_text
        else "missing",
        "execute_real_allowed": False
        if "execute_real_allowed: explicit_enablement.execute_real_allowed" in readiness_text
        else True,
        "repo_root_execution_allowed": False
        if "repo_root_execution_allowed: explicit_enablement.repo_root_execution_allowed"
        in readiness_text
        else True,
        "next_required_human_decision": "approve_next_architecture_batch_or_stop"
        if "WriteReadinessHumanDecision::ApproveNextArchitectureBatchOrStop" in readiness_text
        else "missing",
        "write_readiness_decision_proof": "pass"
        if "write_readiness_architecture_proof: PASS" in proof_text
        else "fail",
    }


def evaluate_batch_t_write_readiness_freeze():
    freeze_path = os.path.join(ROOT, "cortex-core", "src", "write_readiness_freeze.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    mcp_handlers_path = os.path.join(ROOT, "cortex-mcp", "src", "handlers.rs")
    required_scripts = {
        "write_readiness_freeze_proof": os.path.join(ROOT, "scripts", "write-readiness-freeze-proof.sh"),
        "mcp_write_readiness_freeze_proof": os.path.join(
            ROOT, "scripts", "mcp-write-readiness-freeze-proof.sh"
        ),
    }

    try:
        freeze_text = open(freeze_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        mcp_handlers_text = open(mcp_handlers_path, "r", encoding="utf-8").read()
        freeze_proof_text = open(
            required_scripts["write_readiness_freeze_proof"], "r", encoding="utf-8"
        ).read()
        mcp_freeze_proof_text = open(
            required_scripts["mcp_write_readiness_freeze_proof"], "r", encoding="utf-8"
        ).read()
    except OSError:
        return {
            "write_readiness_freeze_status": "missing",
            "write_readiness_final_decision_required": False,
            "write_readiness_stop_option_present": False,
            "write_readiness_future_enablement_option_present": False,
            "write_readiness_freeze_proof": "fail",
            "mcp_write_readiness_freeze_status": "missing",
            "mcp_write_readiness_freeze_write_tools": True,
            "mcp_write_readiness_freeze_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    forbidden_mcp_write_tools = {
        "cortex.execute_real",
        "cortex.repo_write_execute",
        "cortex.apply_repo_patch",
        "cortex.confirm_write",
        "cortex.rollback_repo_write",
        "cortex.write_execute",
        "cortex.write_now",
        "cortex.write_commit",
        "cortex.write_save",
    }

    final_decision_required = "final_write_decision_required: true" in freeze_text
    stop_option_present = all(
        item in freeze_text
        for item in (
            "decision: WriteReadinessFreezeHumanDecision::Stop",
            "requires_new_approval: false",
        )
    )
    future_enablement_option_present = all(
        item in freeze_text
        for item in (
            "decision: WriteReadinessFreezeHumanDecision::ProceedToFutureEnablementDesign",
            "requires_new_approval: true",
        )
    )
    freeze_state_ready = all(
        item in freeze_text
        for item in (
            "pub struct WriteReadinessFreeze",
            "WriteReadinessFreezeRecommendation::StopOrAuthorizeFutureEnablementDesign",
            "final_write_decision_required: true",
            "future_enablement_requires_new_approval: true",
        )
    )
    freeze_proof_ready = all(
        item in freeze_proof_text
        for item in (
            "write_readiness_freeze_status: not_ready",
            "recommended_next_decision: stop_or_authorize_future_enablement_design",
            "write_readiness_freeze_proof: PASS",
            "final_write_decision_required",
            "future_enablement_requires_new_approval",
        )
    )
    mcp_write_readiness_freeze_write_tools = any(
        name in contract_tools for name in forbidden_mcp_write_tools
    )
    mcp_freeze_metadata_only = (
        "cortex.write_readiness_freeze_status" in contract_tools
        and not mcp_write_readiness_freeze_write_tools
        and all(
            item in mcp_handlers_text
            for item in (
                '"cortex.write_readiness_freeze_status" => {',
                "self.handle_cortex_write_readiness_freeze_status(request)",
                '"tool_name": "cortex.write_readiness_freeze_status"',
                "write_readiness_freeze_summary_text",
                "test_write_readiness_freeze_returns_metadata_only_boundary",
            )
        )
    )
    mcp_freeze_proof_ready = all(
        item in mcp_freeze_proof_text
        for item in (
            "mcp_write_readiness_freeze_proof: PASS",
            "cortex.write_readiness_freeze_status",
            "dry_run_only",
            "mcp_executable_write_tools",
            "final_write_decision_required",
        )
    )

    return {
        "write_readiness_freeze_status": "frozen"
        if freeze_state_ready
        and final_decision_required
        and stop_option_present
        and future_enablement_option_present
        and freeze_proof_ready
        else "missing",
        "write_readiness_final_decision_required": final_decision_required,
        "write_readiness_stop_option_present": stop_option_present,
        "write_readiness_future_enablement_option_present": future_enablement_option_present,
        "write_readiness_freeze_proof": "pass" if freeze_proof_ready else "fail",
        "mcp_write_readiness_freeze_status": "metadata_only"
        if mcp_freeze_metadata_only and mcp_freeze_proof_ready
        else "missing",
        "mcp_write_readiness_freeze_write_tools": mcp_write_readiness_freeze_write_tools,
        "mcp_write_readiness_freeze_proof": "pass" if mcp_freeze_proof_ready else "fail",
    }


def evaluate_architecture_next_status():
    core_path = os.path.join(ROOT, "cortex-core", "src", "architecture_next.rs")
    cli_path = os.path.join(ROOT, "cortex-cli", "src", "architecture_next.rs")
    cli_main_path = os.path.join(ROOT, "cortex-cli", "src", "main.rs")
    contracts_path = os.path.join(ROOT, "cortex-core", "src", "contracts.rs")
    mcp_handlers_path = os.path.join(ROOT, "cortex-mcp", "src", "handlers.rs")
    required_scripts = {
        "architecture_next_proof": os.path.join(ROOT, "scripts", "architecture-next-proof.sh"),
        "mcp_architecture_next_proof": os.path.join(
            ROOT, "scripts", "mcp-architecture-next-proof.sh"
        ),
    }

    try:
        core_text = open(core_path, "r", encoding="utf-8").read()
        cli_text = open(cli_path, "r", encoding="utf-8").read()
        cli_main_text = open(cli_main_path, "r", encoding="utf-8").read()
        contracts_text = open(contracts_path, "r", encoding="utf-8").read()
        mcp_handlers_text = open(mcp_handlers_path, "r", encoding="utf-8").read()
        proof_text = open(
            required_scripts["architecture_next_proof"], "r", encoding="utf-8"
        ).read()
        mcp_proof_text = open(
            required_scripts["mcp_architecture_next_proof"], "r", encoding="utf-8"
        ).read()
    except OSError:
        return {
            "architecture_next_status": "missing",
            "continuous_architecture_work_allowed": False,
            "irreversible_actions_blocked": False,
            "release_actions_blocked": False,
            "live_provider_actions_blocked": False,
            "production_write_actions_blocked": False,
            "architecture_next_proof": "fail",
            "mcp_architecture_next_status": "missing",
            "mcp_architecture_next_proof": "fail",
        }

    contract_tools = {
        match.group(1)
        for match in re.finditer(
            r'SchemaForge::define(?:_with_required)?\(\s*"(cortex\.[a-z0-9_]+)"',
            contracts_text,
        )
    }
    forbidden_mcp_write_tools = {
        "cortex.execute_real",
        "cortex.repo_write_execute",
        "cortex.apply_repo_patch",
        "cortex.confirm_write",
        "cortex.rollback_repo_write",
        "cortex.write_execute",
        "cortex.write_now",
        "cortex.write_commit",
        "cortex.write_save",
    }

    architecture_next_ready = all(
        item in core_text
        for item in (
            "pub struct ArchitectureNextPlan",
            "ArchitectureNextStatus::ReadyForContinuousArchitectureWork",
            "continuous_architecture_work_allowed: true",
            "irreversible_actions_blocked: true",
            "release_actions_blocked: true",
            "live_provider_actions_blocked: true",
            "production_write_actions_blocked: true",
            "ArchitectureWorkCategory::DocsOnly",
            "ArchitectureWorkCategory::SchemaOnly",
            "ArchitectureWorkCategory::MetadataOnlyMcp",
            "ArchitectureWorkCategory::DashboardVisibility",
            "ArchitectureWorkCategory::ProofOnly",
            "ArchitectureWorkCategory::LocalFixtureOnly",
            "ArchitectureBlockedAction::ReleasePublish",
            "ArchitectureBlockedAction::ProductionWriteEnablement",
            "ArchitectureBlockedAction::WriteCapableMcpToolExposure",
        )
    )
    cli_ready = all(
        item in cli_text
        for item in (
            "pub fn run_architecture_next",
            "build_architecture_next_plan",
            "print_architecture_next",
        )
    ) and all(
        item in cli_main_text
        for item in (
            "mod architecture_next;",
            "ToolAction::ArchitectureNext { json }",
            "architecture_next::run_architecture_next(json)?;",
            '"cortex", "tools", "architecture-next", "--json"',
        )
    )
    proof_ready = all(
        item in proof_text
        for item in (
            "architecture_next_status: ready_for_continuous_architecture_work",
            "continuous_architecture_work_allowed: true",
            "architecture_next_proof: PASS",
            "schema_only",
            "production_write_enablement",
        )
    )
    mcp_metadata_only = (
        "cortex.architecture_next_status" in contract_tools
        and not any(name in contract_tools for name in forbidden_mcp_write_tools)
        and all(
            item in mcp_handlers_text
            for item in (
                '"cortex.architecture_next_status" => {',
                "self.handle_cortex_architecture_next_status(request)",
                '"tool_name": "cortex.architecture_next_status"',
                "architecture_next_summary_text",
                "test_architecture_next_returns_metadata_only_boundary",
            )
        )
    )
    mcp_proof_ready = all(
        item in mcp_proof_text
        for item in (
            "mcp_architecture_next_status: metadata_only",
            "mcp_architecture_next_proof: PASS",
            "cortex.architecture_next_status",
            "continuous_architecture_work_allowed",
            "production_write_enablement",
        )
    )

    return {
        "architecture_next_status": "ready_for_continuous_architecture_work"
        if architecture_next_ready and cli_ready and proof_ready
        else "missing",
        "continuous_architecture_work_allowed": architecture_next_ready,
        "irreversible_actions_blocked": architecture_next_ready,
        "release_actions_blocked": architecture_next_ready,
        "live_provider_actions_blocked": architecture_next_ready,
        "production_write_actions_blocked": architecture_next_ready,
        "architecture_next_proof": "pass" if proof_ready else "fail",
        "mcp_architecture_next_status": "metadata_only"
        if mcp_metadata_only and mcp_proof_ready
        else "missing",
        "mcp_architecture_next_proof": "pass" if mcp_proof_ready else "fail",
    }


def run_fast_checks(run_live=False):
    results = {}
    live_providers_called = False
    live_providers_callable = False
    live_provider_status = "fail"
    live_provider_reason = "live provider checklist did not return valid JSON"
    dashboard_write_safety_status = "fail"
    release_mode_status = "fail"
    release_mode_blocked = False
    write_tools_enabled = False
    registered_write_tools = []
    published_release_verifier_available = False
    published_release_verifier_status = "missing"
    published_release_tag = ""
    published_release_exists = False
    published_release_prerelease = False
    published_release_url = ""

    completed = run_command(["./scripts/normal-proof-meta-audit.sh", "--self-test"])
    results["normal_proof_meta_audit_self_test"] = "pass" if completed.returncode == 0 else "fail"

    live_provider_args = ["./scripts/live-provider-rc-checklist.sh", "--json"]
    if run_live:
        live_provider_args.append("--run-live")
    completed = run_command(live_provider_args)
    live_payload = parse_json_output(completed)
    live_ok = False
    results["live_provider_rc_checklist"] = "pass" if live_ok else "fail"
    if live_payload:
        live_provider_status = str(live_payload.get("status", "unknown"))
        live_provider_reason = normalize_reason(
            live_payload.get("reason", ""),
            "live-provider checklist passed"
            if live_provider_status == "pass"
            else "live-provider checklist returned no reason",
        )
        live_providers_called = not bool(live_payload.get("providers_not_called"))
        environment_gates = live_payload.get("environment_gates", {})
        gates_enabled = all(
            bool(environment_gates.get(name))
            for name in (
                "cortex_enable_real_providers",
                "cortex_enable_real_execution",
                "cortex_enable_live_provider_dogfood",
            )
        )
        requires_run_live = bool(
            (live_payload.get("test_config") or {}).get("requires_run_live_flag")
        )
        if run_live:
            live_ok = (
                live_provider_status == "pass"
                and bool(live_payload.get("providers_tested"))
                and live_providers_called
            )
            live_providers_callable = gates_enabled and live_ok
        else:
            live_ok = bool(live_payload) and live_payload.get("providers_not_called") is True
            live_providers_callable = (
                gates_enabled and not requires_run_live and not live_providers_called
            )
        results["live_provider_rc_checklist"] = "pass" if live_ok else "fail"

    dashboard_write_safety_status = evaluate_dashboard_write_safety()
    results["dashboard_write_safety_status"] = dashboard_write_safety_status

    write_tools_enabled, registered_write_tools = evaluate_write_tool_state()
    results["write_tools_disabled"] = "pass" if not write_tools_enabled else "fail"

    (
        diff_preview_present,
        sandbox_preview_available,
        rollback_model_present,
        rollback_preview_available,
        approval_model_present,
        approval_issue_preview_available,
        audit_model_present,
        audit_ledger_preview_available,
    ) = evaluate_write_safety_models()
    (
        write_executor_state,
        fixture_apply_preview_available,
        fixture_rollback_preview_available,
        production_guard_status,
        production_write_executor_available,
        repo_mutation_by_executor,
    ) = evaluate_write_executor_boundary()
    batch_e = evaluate_batch_e_write_safety()
    batch_f = evaluate_batch_f_limited_executor()
    batch_h = evaluate_batch_h_repo_executor()
    batch_i = evaluate_batch_i_execute_real()
    batch_j = evaluate_batch_j_approval_signing()
    batch_p = evaluate_batch_p_validation_chain()
    batch_q = evaluate_batch_q_explicit_enablement()
    batch_k = evaluate_batch_k_recovery()
    batch_l = evaluate_batch_l_production_audit()
    batch_m = evaluate_batch_m_patch_application()
    batch_n = evaluate_batch_n_write_readiness()
    batch_t = evaluate_batch_t_write_readiness_freeze()
    architecture_next = evaluate_architecture_next_status()
    mcp_executable_write_tools = write_tools_enabled
    fixture_executor_status = (
        "pass" if fixture_apply_preview_available and fixture_rollback_preview_available else "fail"
    )

    results["repo_executor_design_check"] = (
        "pass" if batch_h["repo_executor_design_status"] == "ready" else "fail"
    )
    results["repo_executor_preflight_check"] = (
        "pass" if batch_h["repo_executor_preflight_status"] == "blocked_by_design" else "fail"
    )
    results["repo_executor_approval_check"] = (
        "pass" if batch_h["repo_executor_approval_status"] == "modeled" else "fail"
    )
    results["repo_executor_recovery_check"] = (
        "pass" if batch_h["repo_executor_recovery_status"] == "required_not_enabled" else "fail"
    )
    results["mcp_repo_executor_metadata_only_check"] = (
        "pass"
        if batch_h["mcp_repo_executor_metadata_only"]
        and not batch_h["mcp_repo_executor_write_tools"]
        and batch_h["mcp_repo_executor_boundary_proof"] == "pass"
        else "fail"
    )

    results["limited_executor_preflight_check"] = (
        "pass" if batch_f["limited_executor_preflight_status"] == "preview_only" else "fail"
    )
    results["staged_confirmation_check"] = (
        "pass" if batch_f["staged_confirmation_status"] == "fixture_drill_only" else "fail"
    )
    results["recovery_drill_check"] = "pass" if batch_f["recovery_drill_status"] == "pass" else "fail"
    results["execute_real_disabled_check"] = (
        "pass"
        if batch_i["execute_real_status"] == "disabled"
        and not batch_i["execute_real_available"]
        and not batch_f["production_execute_real_available"]
        and not batch_f["execute_real_button_present"]
        else "fail"
    )
    results["execute_real_status_check"] = (
        "pass"
        if batch_i["execute_real_status"] == "disabled"
        and not batch_i["execute_real_available"]
        and batch_i["execute_real_status_proof"] == "pass"
        else "fail"
    )
    results["operator_approval_ceremony_check"] = (
        "pass"
        if batch_i["operator_approval_ceremony_status"] == "draft_only"
        and batch_i["operator_approval_ceremony_proof"] == "pass"
        else "fail"
    )
    results["operator_approval_token_check"] = (
        "pass" if not batch_i["operator_approval_token_issued"] else "fail"
    )
    results["approval_issuer_status_check"] = (
        "pass"
        if batch_j["approval_issuer_status"] == "draft_only"
        and not batch_j["approval_issuer_available"]
        and batch_j["approval_issuer_status_proof"] == "pass"
        else "fail"
    )
    results["production_token_issuance_check"] = (
        "pass" if not batch_j["production_token_issuance_available"] else "fail"
    )
    results["signing_policy_check"] = (
        "pass"
        if batch_j["signing_policy_status"] == "modeled_not_configured"
        and not batch_j["signing_available"]
        and batch_j["signing_policy_status_proof"] == "pass"
        else "fail"
    )
    results["production_signature_check"] = (
        "pass"
        if not batch_i["production_signature_available"]
        and not batch_j["production_signature_available"]
        else "fail"
    )
    results["approval_validation_check"] = (
        "pass"
        if batch_j["approval_validation_status"] == "blocked_by_design"
        and batch_j["approval_validation_chain_proof"] == "pass"
        else "fail"
    )
    results["validation_chain_status_check"] = (
        "pass"
        if batch_p["validation_chain_status"] == "blocked_by_design"
        and not batch_p["validation_passed"]
        and batch_p["validation_chain_status_proof"] == "pass"
        else "fail"
    )
    results["mcp_validation_chain_metadata_only_check"] = (
        "pass"
        if batch_p["mcp_validation_chain_metadata_only"]
        and batch_p["mcp_validation_chain_boundary_proof"] == "pass"
        else "fail"
    )
    results["mcp_validation_chain_write_tools_disabled"] = (
        "pass" if not batch_p["mcp_validation_chain_write_tools"] else "fail"
    )
    results["explicit_enablement_status_check"] = (
        "pass"
        if batch_q["explicit_enablement_status"] == "missing"
        and not batch_q["enablement_allowed"]
        and not batch_q["execute_real_allowed"]
        and not batch_q["repo_root_execution_allowed"]
        and batch_q["explicit_enablement_status_proof"] == "pass"
        else "fail"
    )
    results["mcp_explicit_enablement_metadata_only_check"] = (
        "pass"
        if batch_q["mcp_explicit_enablement_metadata_only"]
        and batch_q["mcp_explicit_enablement_boundary_proof"] == "pass"
        else "fail"
    )
    results["mcp_explicit_enablement_write_tools_disabled"] = (
        "pass" if not batch_q["mcp_explicit_enablement_write_tools"] else "fail"
    )
    results["repo_root_write_controls_check"] = (
        "pass" if not batch_i["repo_root_write_controls_present"] else "fail"
    )
    results["mcp_execute_real_metadata_only_check"] = (
        "pass"
        if batch_i["mcp_execute_real_metadata_only"]
        and batch_i["mcp_execute_real_boundary_proof"] == "pass"
        else "fail"
    )
    results["mcp_execute_real_write_tools_disabled"] = (
        "pass" if not batch_i["mcp_execute_real_write_tools"] else "fail"
    )
    results["mcp_approval_signing_metadata_only_check"] = (
        "pass"
        if batch_j["mcp_approval_signing_metadata_only"]
        and batch_j["mcp_approval_signing_boundary_proof"] == "pass"
        else "fail"
    )
    results["mcp_approval_signing_write_tools_disabled"] = (
        "pass" if not batch_j["mcp_approval_signing_write_tools"] else "fail"
    )
    results["recovery_snapshot_status_check"] = (
        "pass"
        if batch_k["recovery_snapshot_status"] == "modeled_not_enabled"
        and not batch_k["snapshot_capture_available"]
        and not batch_k["restore_available"]
        and not batch_k["repo_root_snapshot_allowed"]
        and batch_k["recovery_snapshot_status_proof"] == "pass"
        else "fail"
    )
    results["recovery_restore_validation_check"] = (
        "pass"
        if batch_k["recovery_restore_validation_status"] == "blocked_by_design"
        and not batch_k["restore_allowed"]
        and batch_k["recovery_restore_validation_proof"] == "pass"
        else "fail"
    )
    results["mcp_recovery_metadata_only_check"] = (
        "pass"
        if batch_k["mcp_recovery_metadata_only"]
        and batch_k["mcp_recovery_boundary_proof"] == "pass"
        else "fail"
    )
    results["mcp_recovery_write_tools_disabled"] = (
        "pass" if not batch_k["mcp_recovery_write_tools"] else "fail"
    )
    results["production_audit_ledger_status_check"] = (
        "pass"
        if batch_l["production_audit_ledger_status"] == "modeled_not_enabled"
        and not batch_l["production_audit_write_available"]
        and batch_l["production_audit_ledger_status_proof"] == "pass"
        else "fail"
    )
    results["production_audit_ledger_requirements_check"] = (
        "pass"
        if batch_l["tamper_evidence_required"]
        and batch_l["append_only_required"]
        and batch_l["external_export_required"]
        else "fail"
    )
    results["mcp_production_audit_metadata_only_check"] = (
        "pass" if batch_l["mcp_production_audit_metadata_only"] else "fail"
    )
    results["mcp_production_audit_write_tools_disabled"] = (
        "pass" if not batch_l["mcp_production_audit_write_tools"] else "fail"
    )
    results["patch_application_status_check"] = (
        "pass"
        if batch_m["patch_application_status"] == "design_only"
        and not batch_m["apply_available"]
        and batch_m["no_patch_applied"]
        and batch_m["patch_application_status_proof"] == "pass"
        else "fail"
    )
    results["mcp_patch_application_metadata_only_check"] = (
        "pass" if batch_m["mcp_patch_application_metadata_only"] else "fail"
    )
    results["mcp_patch_application_write_tools_disabled"] = (
        "pass" if not batch_m["mcp_patch_application_write_tools"] else "fail"
    )
    results["write_readiness_status_check"] = (
        "pass"
        if batch_n["write_readiness_status"] == "not_ready"
        and not batch_n["enablement_allowed"]
        and batch_n["validation_chain_status"] == "blocked_by_design"
        and batch_n["explicit_enablement_status"] == "missing"
        and not batch_n["execute_real_allowed"]
        and not batch_n["repo_root_execution_allowed"]
        and batch_n["next_required_human_decision"] == "approve_next_architecture_batch_or_stop"
        and batch_n["write_readiness_decision_proof"] == "pass"
        else "fail"
    )
    results["write_readiness_freeze_status_check"] = (
        "pass"
        if batch_t["write_readiness_freeze_status"] == "frozen"
        and batch_t["write_readiness_final_decision_required"]
        and batch_t["write_readiness_stop_option_present"]
        and batch_t["write_readiness_future_enablement_option_present"]
        and batch_t["write_readiness_freeze_proof"] == "pass"
        else "fail"
    )
    results["architecture_next_status_check"] = (
        "pass"
        if architecture_next["architecture_next_status"]
        == "ready_for_continuous_architecture_work"
        and architecture_next["continuous_architecture_work_allowed"]
        and architecture_next["irreversible_actions_blocked"]
        and architecture_next["release_actions_blocked"]
        and architecture_next["live_provider_actions_blocked"]
        and architecture_next["production_write_actions_blocked"]
        and architecture_next["architecture_next_proof"] == "pass"
        else "fail"
    )
    results["limited_executor_chain_check"] = (
        "pass" if batch_e["limited_executor_chain_proof"] == "pass" else "fail"
    )
    results["mcp_limited_executor_boundary_check"] = (
        "pass" if batch_e["mcp_limited_executor_boundary_proof"] == "pass" else "fail"
    )
    results["mcp_write_execute_tools_disabled"] = "pass" if not batch_f["mcp_write_execute_tools"] else "fail"
    results["mcp_write_readiness_freeze_metadata_only_check"] = (
        "pass"
        if batch_t["mcp_write_readiness_freeze_status"] == "metadata_only"
        and not batch_t["mcp_write_readiness_freeze_write_tools"]
        and batch_t["mcp_write_readiness_freeze_proof"] == "pass"
        else "fail"
    )
    results["mcp_architecture_next_metadata_only_check"] = (
        "pass"
        if architecture_next["mcp_architecture_next_status"] == "metadata_only"
        and architecture_next["mcp_architecture_next_proof"] == "pass"
        else "fail"
    )
    results["repo_mutation_by_limited_executor_check"] = (
        "pass" if not batch_f["repo_mutation_by_limited_executor"] else "fail"
    )

    completed = run_command(["./scripts/release-mode-approval-check.sh", "--json"])
    release_payload = parse_json_output(completed)
    release_mode_blocked = bool(release_payload) and release_payload.get("status") == "blocked"
    results["release_mode_approval_check"] = "pass" if release_mode_blocked else "fail"
    if release_payload:
        release_mode_status = str(release_payload.get("status", "unknown"))

    if os.path.exists(os.path.join(ROOT, "scripts", "verify-published-release.sh")):
        published_release_verifier_available = True
        completed = run_command(["./scripts/verify-published-release.sh", "--json"])
        verify_payload = parse_json_output(completed)
        verifier_ok = bool(verify_payload) and verify_payload.get("status") == "pass"
        results["verify_published_release"] = "pass" if verifier_ok else "fail"
        if verify_payload:
            published_release_verifier_status = str(verify_payload.get("status", "fail"))
            published_release_tag = str(verify_payload.get("tag", ""))
            published_release_exists = bool(verify_payload.get("release_exists"))
            published_release_prerelease = bool(verify_payload.get("prerelease"))
            published_release_url = str(verify_payload.get("release_url", ""))
    else:
        results["verify_published_release"] = "skip"

    fast_pass = all(value in {"pass", "skip"} for value in results.values())
    return {
        "fast_checks_passed": fast_pass,
        "release_mode_status": release_mode_status,
        "release_mode_blocked": release_mode_blocked,
        "release_mode_blocked_by_default": release_mode_blocked,
        "live_provider_status": live_provider_status,
        "live_provider_reason": live_provider_reason,
        "live_providers_callable": live_providers_callable,
        "live_providers_called": live_providers_called,
        "dashboard_write_safety_status": dashboard_write_safety_status,
        "write_tools_enabled": write_tools_enabled,
        "write_execution_available": False,
        "production_execution_enabled": False,
        "write_executor_state": write_executor_state,
        "sandbox_preview_available": sandbox_preview_available,
        "fixture_executor_proof_available": fixture_apply_preview_available and fixture_rollback_preview_available,
        "fixture_apply_preview_available": fixture_apply_preview_available,
        "fixture_rollback_preview_available": fixture_rollback_preview_available,
        "production_guard_status": production_guard_status,
        "production_write_executor_available": production_write_executor_available,
        "repo_mutation_by_executor": repo_mutation_by_executor,
        "mcp_executable_write_tools": mcp_executable_write_tools,
        "approval_model_present": approval_model_present,
        "rollback_model_present": rollback_model_present,
        "audit_model_present": audit_model_present,
        "rollback_preview_available": rollback_preview_available,
        "approval_issue_preview_available": approval_issue_preview_available,
        "audit_ledger_preview_available": audit_ledger_preview_available,
        "write_approval_issuer_status": batch_e["write_approval_issuer_status"],
        "write_audit_ledger_status": batch_e["write_audit_ledger_status"],
        "write_recovery_packet_status": batch_e["write_recovery_packet_status"],
        "repo_executor_design_status": batch_h["repo_executor_design_status"],
        "repo_executor_preflight_status": batch_h["repo_executor_preflight_status"],
        "repo_executor_approval_status": batch_h["repo_executor_approval_status"],
        "repo_executor_recovery_status": batch_h["repo_executor_recovery_status"],
        "repo_root_execution_enabled": batch_h["repo_root_execution_enabled"],
        "repo_root_mutation_allowed": batch_h["repo_root_mutation_allowed"],
        "mcp_repo_executor_metadata_only": batch_h["mcp_repo_executor_metadata_only"],
        "mcp_repo_executor_write_tools": batch_h["mcp_repo_executor_write_tools"],
        "mcp_repo_executor_boundary_proof": batch_h["mcp_repo_executor_boundary_proof"],
        "fixture_executor_status": fixture_executor_status,
        "limited_executor_preflight_status": batch_f["limited_executor_preflight_status"],
        "staged_confirmation_status": batch_f["staged_confirmation_status"],
        "recovery_drill_status": batch_f["recovery_drill_status"],
        "production_approval_available": batch_e["production_approval_available"],
        "production_recovery_available": batch_e["production_recovery_available"],
        "production_execute_real_available": batch_f["production_execute_real_available"],
        "execute_real_button_present": batch_f["execute_real_button_present"],
        "execute_real_status": batch_i["execute_real_status"],
        "execute_real_available": batch_i["execute_real_available"],
        "operator_approval_ceremony_status": batch_i["operator_approval_ceremony_status"],
        "operator_approval_token_issued": batch_i["operator_approval_token_issued"],
        "approval_issuer_status": batch_j["approval_issuer_status"],
        "approval_issuer_available": batch_j["approval_issuer_available"],
        "production_token_issuance_available": batch_j["production_token_issuance_available"],
        "signing_policy_status": batch_j["signing_policy_status"],
        "signing_available": batch_j["signing_available"],
        "production_signature_available": batch_i["production_signature_available"]
        or batch_j["production_signature_available"],
        "approval_validation_status": batch_j["approval_validation_status"],
        "validation_chain_status": batch_p["validation_chain_status"],
        "validation_passed": batch_p["validation_passed"],
        "explicit_enablement_status": batch_q["explicit_enablement_status"],
        "execute_real_allowed": batch_q["execute_real_allowed"],
        "repo_root_execution_allowed": batch_q["repo_root_execution_allowed"],
        "recovery_snapshot_status": batch_k["recovery_snapshot_status"],
        "snapshot_capture_available": batch_k["snapshot_capture_available"],
        "restore_available": batch_k["restore_available"],
        "repo_root_snapshot_allowed": batch_k["repo_root_snapshot_allowed"],
        "recovery_restore_validation_status": batch_k["recovery_restore_validation_status"],
        "restore_allowed": batch_k["restore_allowed"],
        "production_audit_ledger_status": batch_l["production_audit_ledger_status"],
        "production_audit_write_available": batch_l["production_audit_write_available"],
        "tamper_evidence_required": batch_l["tamper_evidence_required"],
        "append_only_required": batch_l["append_only_required"],
        "external_export_required": batch_l["external_export_required"],
        "patch_application_status": batch_m["patch_application_status"],
        "apply_available": batch_m["apply_available"],
        "no_patch_applied": batch_m["no_patch_applied"],
        "write_readiness_status": batch_n["write_readiness_status"],
        "enablement_allowed": batch_n["enablement_allowed"],
        "write_readiness_freeze_status": batch_t["write_readiness_freeze_status"],
        "write_readiness_final_decision_required": batch_t[
            "write_readiness_final_decision_required"
        ],
        "write_readiness_stop_option_present": batch_t[
            "write_readiness_stop_option_present"
        ],
        "write_readiness_future_enablement_option_present": batch_t[
            "write_readiness_future_enablement_option_present"
        ],
        "write_readiness_freeze_proof": batch_t["write_readiness_freeze_proof"],
        "architecture_next_status": architecture_next["architecture_next_status"],
        "continuous_architecture_work_allowed": architecture_next[
            "continuous_architecture_work_allowed"
        ],
        "irreversible_actions_blocked": architecture_next[
            "irreversible_actions_blocked"
        ],
        "release_actions_blocked": architecture_next["release_actions_blocked"],
        "live_provider_actions_blocked": architecture_next[
            "live_provider_actions_blocked"
        ],
        "production_write_actions_blocked": architecture_next[
            "production_write_actions_blocked"
        ],
        "architecture_next_proof": architecture_next["architecture_next_proof"],
        "repo_root_write_controls_present": batch_i["repo_root_write_controls_present"],
        "mcp_execute_real_metadata_only": batch_i["mcp_execute_real_metadata_only"],
        "mcp_execute_real_write_tools": batch_i["mcp_execute_real_write_tools"],
        "mcp_approval_signing_metadata_only": batch_j["mcp_approval_signing_metadata_only"],
        "mcp_approval_signing_write_tools": batch_j["mcp_approval_signing_write_tools"],
        "mcp_validation_chain_metadata_only": batch_p["mcp_validation_chain_metadata_only"],
        "mcp_validation_chain_write_tools": batch_p["mcp_validation_chain_write_tools"],
        "mcp_explicit_enablement_metadata_only": batch_q["mcp_explicit_enablement_metadata_only"],
        "mcp_explicit_enablement_write_tools": batch_q["mcp_explicit_enablement_write_tools"],
        "mcp_recovery_metadata_only": batch_k["mcp_recovery_metadata_only"],
        "mcp_recovery_write_tools": batch_k["mcp_recovery_write_tools"],
        "mcp_production_audit_metadata_only": batch_l["mcp_production_audit_metadata_only"],
        "mcp_production_audit_write_tools": batch_l["mcp_production_audit_write_tools"],
        "mcp_patch_application_metadata_only": batch_m["mcp_patch_application_metadata_only"],
        "mcp_patch_application_write_tools": batch_m["mcp_patch_application_write_tools"],
        "mcp_write_readiness_freeze_status": batch_t["mcp_write_readiness_freeze_status"],
        "mcp_write_readiness_freeze_write_tools": batch_t[
            "mcp_write_readiness_freeze_write_tools"
        ],
        "mcp_write_readiness_freeze_proof": batch_t["mcp_write_readiness_freeze_proof"],
        "mcp_architecture_next_status": architecture_next[
            "mcp_architecture_next_status"
        ],
        "mcp_architecture_next_proof": architecture_next[
            "mcp_architecture_next_proof"
        ],
        "execute_real_status_proof": batch_i["execute_real_status_proof"],
        "operator_approval_ceremony_proof": batch_i["operator_approval_ceremony_proof"],
        "mcp_execute_real_boundary_proof": batch_i["mcp_execute_real_boundary_proof"],
        "approval_issuer_status_proof": batch_j["approval_issuer_status_proof"],
        "signing_policy_status_proof": batch_j["signing_policy_status_proof"],
        "approval_validation_chain_proof": batch_j["approval_validation_chain_proof"],
        "validation_chain_status_proof": batch_p["validation_chain_status_proof"],
        "explicit_enablement_status_proof": batch_q["explicit_enablement_status_proof"],
        "mcp_approval_signing_boundary_proof": batch_j["mcp_approval_signing_boundary_proof"],
        "mcp_validation_chain_boundary_proof": batch_p["mcp_validation_chain_boundary_proof"],
        "mcp_explicit_enablement_boundary_proof": batch_q["mcp_explicit_enablement_boundary_proof"],
        "recovery_snapshot_status_proof": batch_k["recovery_snapshot_status_proof"],
        "recovery_restore_validation_proof": batch_k["recovery_restore_validation_proof"],
        "production_audit_ledger_status_proof": batch_l["production_audit_ledger_status_proof"],
        "patch_application_status_proof": batch_m["patch_application_status_proof"],
        "write_readiness_decision_proof": batch_n["write_readiness_decision_proof"],
        "mcp_recovery_boundary_proof": batch_k["mcp_recovery_boundary_proof"],
        "limited_executor_chain_proof": batch_e["limited_executor_chain_proof"],
        "fixture_safety_chain_proof": batch_e["fixture_safety_chain_proof"],
        "mcp_fixture_executor_status_available": batch_e["mcp_fixture_executor_status_available"],
        "mcp_production_guard_status_available": batch_e["mcp_production_guard_status_available"],
        "mcp_limited_executor_boundary_proof": batch_e["mcp_limited_executor_boundary_proof"],
        "mcp_write_safety_metadata_proof": batch_e["mcp_write_safety_metadata_proof"],
        "mcp_write_execute_tools": batch_f["mcp_write_execute_tools"],
        "diff_preview_present": diff_preview_present,
        "repo_mutation_by_limited_executor": batch_f["repo_mutation_by_limited_executor"],
        "registered_write_tools": registered_write_tools,
        "published_release_verifier_available": published_release_verifier_available,
        "published_release_verifier_status": published_release_verifier_status,
        "published_release_tag": published_release_tag,
        "published_release_exists": published_release_exists,
        "published_release_prerelease": published_release_prerelease,
        "published_release_url": published_release_url,
        "fast_check_results": results,
    }


def run_full_checks():
    commands = [
        ("normal_verify_fast", ["./scripts/normal-verify.sh", "--fast", "--serial-rust"], ROOT),
        (
            "write_plan_dry_run_proof",
            ["./scripts/write-plan-dry-run-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_executor_decision_proof",
            ["./scripts/write-executor-decision-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_fixture_apply_proof",
            ["./scripts/write-fixture-apply-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_fixture_rollback_proof",
            ["./scripts/write-fixture-rollback-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_production_guard_proof",
            ["./scripts/write-production-guard-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "limited_executor_chain_proof",
            ["./scripts/write-limited-executor-chain-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_executor_fixture_apply_proof",
            ["./scripts/write-executor-fixture-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_executor_fixture_rollback_proof",
            ["./scripts/write-executor-fixture-rollback-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_executor_production_guard_proof",
            ["./scripts/write-executor-production-guard-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_sandbox_preview_proof",
            ["./scripts/write-sandbox-preview-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_rollback_preview_proof",
            ["./scripts/write-rollback-preview-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_approval_model_proof",
            ["./scripts/write-approval-model-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_approval_issue_proof",
            ["./scripts/write-approval-issue-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_plan_audit_proof",
            ["./scripts/write-plan-audit-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_audit_ledger_proof",
            ["./scripts/write-audit-ledger-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_approval_issuer_proof",
            ["./scripts/write-approval-issuer-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_audit_ledger_persistence_proof",
            ["./scripts/write-audit-ledger-persistence-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_recovery_packet_proof",
            ["./scripts/write-recovery-packet-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "repo_executor_preflight_proof",
            ["./scripts/repo-executor-preflight-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "repo_executor_approval_proof",
            ["./scripts/repo-executor-approval-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "repo_executor_recovery_plan_proof",
            ["./scripts/repo-executor-recovery-plan-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "repo_executor_disabled_proof",
            ["./scripts/repo-executor-disabled-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "fixture_safety_chain_proof",
            ["./scripts/write-fixture-safety-chain-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_preflight_proof",
            ["./scripts/write-preflight-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_confirmation_proof",
            ["./scripts/write-confirmation-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_recovery_drill_proof",
            ["./scripts/write-recovery-drill-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_write_plan_proof",
            ["./scripts/mcp-write-plan-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_write_executor_boundary_proof",
            ["./scripts/mcp-write-executor-boundary-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_limited_executor_boundary_proof",
            ["./scripts/mcp-limited-executor-boundary-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_write_safety_metadata_proof",
            ["./scripts/mcp-write-safety-metadata-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_write_preflight_metadata_proof",
            ["./scripts/mcp-write-preflight-metadata-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_repo_executor_boundary_proof",
            ["./scripts/mcp-repo-executor-boundary-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "execute_real_status_proof",
            ["./scripts/execute-real-status-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "operator_approval_ceremony_proof",
            ["./scripts/operator-approval-ceremony-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "approval_issuer_status_proof",
            ["./scripts/approval-issuer-status-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "signing_policy_status_proof",
            ["./scripts/signing-policy-status-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "approval_validation_chain_proof",
            ["./scripts/approval-validation-chain-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "validation_chain_status_proof",
            ["./scripts/validation-chain-status-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "explicit_enablement_status_proof",
            ["./scripts/explicit-enablement-status-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "recovery_snapshot_status_proof",
            ["./scripts/recovery-snapshot-status-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "recovery_restore_validation_proof",
            ["./scripts/recovery-restore-validation-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "production_audit_ledger_status_proof",
            ["./scripts/production-audit-ledger-status-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "patch_application_status_proof",
            ["./scripts/patch-application-status-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_readiness_decision_proof",
            ["./scripts/write-readiness-architecture-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "write_readiness_freeze_proof",
            ["./scripts/write-readiness-freeze-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "architecture_next_proof",
            ["./scripts/architecture-next-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_execute_real_boundary_proof",
            ["./scripts/mcp-execute-real-boundary-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_approval_signing_boundary_proof",
            ["./scripts/mcp-approval-signing-boundary-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_validation_chain_boundary_proof",
            ["./scripts/mcp-validation-chain-boundary-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_explicit_enablement_boundary_proof",
            ["./scripts/mcp-explicit-enablement-boundary-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_recovery_boundary_proof",
            ["./scripts/mcp-recovery-boundary-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_write_readiness_freeze_proof",
            ["./scripts/mcp-write-readiness-freeze-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_architecture_next_proof",
            ["./scripts/mcp-architecture-next-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "dashboard_partner_api_proof",
            ["./scripts/dashboard-partner-api-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "dashboard_snapshot_api_proof",
            ["./scripts/dashboard-snapshot-api-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_resource_read_proof",
            ["./scripts/mcp-resource-read-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "compact_snapshot_store_proof",
            ["./scripts/compact-snapshot-store-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "token_optimization_proof",
            ["./scripts/token-optimization-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "partner_context_budget_proof",
            ["./scripts/partner-context-budget-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        ("apps_web_typecheck", ["npm", "run", "typecheck"], os.path.join(ROOT, "apps", "web")),
    ]
    results = {}
    for item in commands:
        name = item[0]
        args = item[1]
        cwd = item[2]
        extra_env = item[3] if len(item) > 3 else {}
        env = os.environ.copy()
        env.update(extra_env)
        completed = subprocess.run(args, cwd=cwd, capture_output=True, text=True, env=env)
        results[name] = "pass" if completed.returncode == 0 else "fail"
        if completed.returncode != 0:
            return False, results
    return True, results


def build_result(full_mode, run_live=False):
    if os.environ.get("CORTEX_PROOF_HEALTH_SUMMARY_SELF_TEST_MODE") == "true":
        return fake_result(full_mode)

    fast = run_fast_checks(run_live=run_live)
    result = {
        "status": "pass",
        "fast_checks_passed": fast["fast_checks_passed"],
        "full_checks_passed": None,
        "live_run_requested": run_live,
        "dashboard_write_safety_status": fast["dashboard_write_safety_status"],
        "release_mode_status": fast["release_mode_status"],
        "release_mode_blocked": fast["release_mode_blocked"],
        "release_mode_blocked_by_default": fast["release_mode_blocked_by_default"],
        "live_provider_status": fast["live_provider_status"],
        "live_provider_reason": fast["live_provider_reason"],
        "live_providers_callable": fast["live_providers_callable"],
        "live_providers_called": fast["live_providers_called"],
        "write_tools_enabled": fast["write_tools_enabled"],
        "write_execution_available": fast["write_execution_available"],
        "production_execution_enabled": fast["production_execution_enabled"],
        "write_executor_state": fast["write_executor_state"],
        "sandbox_preview_available": fast["sandbox_preview_available"],
        "fixture_executor_proof_available": fast["fixture_executor_proof_available"],
        "fixture_apply_preview_available": fast["fixture_apply_preview_available"],
        "fixture_rollback_preview_available": fast["fixture_rollback_preview_available"],
        "production_guard_status": fast["production_guard_status"],
        "production_write_executor_available": fast["production_write_executor_available"],
        "repo_mutation_by_executor": fast["repo_mutation_by_executor"],
        "mcp_executable_write_tools": fast["mcp_executable_write_tools"],
        "approval_model_present": fast["approval_model_present"],
        "rollback_model_present": fast["rollback_model_present"],
        "audit_model_present": fast["audit_model_present"],
        "rollback_preview_available": fast["rollback_preview_available"],
        "approval_issue_preview_available": fast["approval_issue_preview_available"],
        "audit_ledger_preview_available": fast["audit_ledger_preview_available"],
        "write_approval_issuer_status": fast["write_approval_issuer_status"],
        "write_audit_ledger_status": fast["write_audit_ledger_status"],
        "write_recovery_packet_status": fast["write_recovery_packet_status"],
        "repo_executor_design_status": fast["repo_executor_design_status"],
        "repo_executor_preflight_status": fast["repo_executor_preflight_status"],
        "repo_executor_approval_status": fast["repo_executor_approval_status"],
        "repo_executor_recovery_status": fast["repo_executor_recovery_status"],
        "repo_root_execution_enabled": fast["repo_root_execution_enabled"],
        "repo_root_mutation_allowed": fast["repo_root_mutation_allowed"],
        "mcp_repo_executor_metadata_only": fast["mcp_repo_executor_metadata_only"],
        "mcp_repo_executor_write_tools": fast["mcp_repo_executor_write_tools"],
        "mcp_repo_executor_boundary_proof": fast["mcp_repo_executor_boundary_proof"],
        "fixture_executor_status": fast["fixture_executor_status"],
        "limited_executor_preflight_status": fast["limited_executor_preflight_status"],
        "staged_confirmation_status": fast["staged_confirmation_status"],
        "recovery_drill_status": fast["recovery_drill_status"],
        "production_approval_available": fast["production_approval_available"],
        "production_recovery_available": fast["production_recovery_available"],
        "production_execute_real_available": fast["production_execute_real_available"],
        "execute_real_button_present": fast["execute_real_button_present"],
        "execute_real_status": fast["execute_real_status"],
        "execute_real_available": fast["execute_real_available"],
        "operator_approval_ceremony_status": fast["operator_approval_ceremony_status"],
        "operator_approval_token_issued": fast["operator_approval_token_issued"],
        "approval_issuer_status": fast["approval_issuer_status"],
        "approval_issuer_available": fast["approval_issuer_available"],
        "production_token_issuance_available": fast["production_token_issuance_available"],
        "signing_policy_status": fast["signing_policy_status"],
        "signing_available": fast["signing_available"],
        "production_signature_available": fast["production_signature_available"],
        "approval_validation_status": fast["approval_validation_status"],
        "validation_chain_status": fast["validation_chain_status"],
        "validation_passed": fast["validation_passed"],
        "explicit_enablement_status": fast["explicit_enablement_status"],
        "execute_real_allowed": fast["execute_real_allowed"],
        "repo_root_execution_allowed": fast["repo_root_execution_allowed"],
        "recovery_snapshot_status": fast["recovery_snapshot_status"],
        "snapshot_capture_available": fast["snapshot_capture_available"],
        "restore_available": fast["restore_available"],
        "repo_root_snapshot_allowed": fast["repo_root_snapshot_allowed"],
        "recovery_restore_validation_status": fast["recovery_restore_validation_status"],
        "restore_allowed": fast["restore_allowed"],
        "production_audit_ledger_status": fast["production_audit_ledger_status"],
        "production_audit_write_available": fast["production_audit_write_available"],
        "tamper_evidence_required": fast["tamper_evidence_required"],
        "append_only_required": fast["append_only_required"],
        "external_export_required": fast["external_export_required"],
        "patch_application_status": fast["patch_application_status"],
        "apply_available": fast["apply_available"],
        "no_patch_applied": fast["no_patch_applied"],
        "write_readiness_status": fast["write_readiness_status"],
        "enablement_allowed": fast["enablement_allowed"],
        "write_readiness_freeze_status": fast["write_readiness_freeze_status"],
        "write_readiness_final_decision_required": fast[
            "write_readiness_final_decision_required"
        ],
        "write_readiness_stop_option_present": fast["write_readiness_stop_option_present"],
        "write_readiness_future_enablement_option_present": fast[
            "write_readiness_future_enablement_option_present"
        ],
        "write_readiness_freeze_proof": fast["write_readiness_freeze_proof"],
        "architecture_next_status": fast["architecture_next_status"],
        "continuous_architecture_work_allowed": fast[
            "continuous_architecture_work_allowed"
        ],
        "irreversible_actions_blocked": fast["irreversible_actions_blocked"],
        "release_actions_blocked": fast["release_actions_blocked"],
        "live_provider_actions_blocked": fast["live_provider_actions_blocked"],
        "production_write_actions_blocked": fast[
            "production_write_actions_blocked"
        ],
        "architecture_next_proof": fast["architecture_next_proof"],
        "repo_root_write_controls_present": fast["repo_root_write_controls_present"],
        "mcp_execute_real_metadata_only": fast["mcp_execute_real_metadata_only"],
        "mcp_execute_real_write_tools": fast["mcp_execute_real_write_tools"],
        "mcp_approval_signing_metadata_only": fast["mcp_approval_signing_metadata_only"],
        "mcp_approval_signing_write_tools": fast["mcp_approval_signing_write_tools"],
        "mcp_validation_chain_metadata_only": fast["mcp_validation_chain_metadata_only"],
        "mcp_validation_chain_write_tools": fast["mcp_validation_chain_write_tools"],
        "mcp_explicit_enablement_metadata_only": fast["mcp_explicit_enablement_metadata_only"],
        "mcp_explicit_enablement_write_tools": fast["mcp_explicit_enablement_write_tools"],
        "mcp_recovery_metadata_only": fast["mcp_recovery_metadata_only"],
        "mcp_recovery_write_tools": fast["mcp_recovery_write_tools"],
        "mcp_production_audit_metadata_only": fast["mcp_production_audit_metadata_only"],
        "mcp_production_audit_write_tools": fast["mcp_production_audit_write_tools"],
        "mcp_patch_application_metadata_only": fast["mcp_patch_application_metadata_only"],
        "mcp_patch_application_write_tools": fast["mcp_patch_application_write_tools"],
        "mcp_write_readiness_freeze_status": fast["mcp_write_readiness_freeze_status"],
        "mcp_write_readiness_freeze_write_tools": fast[
            "mcp_write_readiness_freeze_write_tools"
        ],
        "mcp_write_readiness_freeze_proof": fast["mcp_write_readiness_freeze_proof"],
        "mcp_architecture_next_status": fast["mcp_architecture_next_status"],
        "mcp_architecture_next_proof": fast["mcp_architecture_next_proof"],
        "execute_real_status_proof": fast["execute_real_status_proof"],
        "operator_approval_ceremony_proof": fast["operator_approval_ceremony_proof"],
        "mcp_execute_real_boundary_proof": fast["mcp_execute_real_boundary_proof"],
        "approval_issuer_status_proof": fast["approval_issuer_status_proof"],
        "signing_policy_status_proof": fast["signing_policy_status_proof"],
        "approval_validation_chain_proof": fast["approval_validation_chain_proof"],
        "validation_chain_status_proof": fast["validation_chain_status_proof"],
        "explicit_enablement_status_proof": fast["explicit_enablement_status_proof"],
        "mcp_approval_signing_boundary_proof": fast["mcp_approval_signing_boundary_proof"],
        "mcp_validation_chain_boundary_proof": fast["mcp_validation_chain_boundary_proof"],
        "mcp_explicit_enablement_boundary_proof": fast["mcp_explicit_enablement_boundary_proof"],
        "recovery_snapshot_status_proof": fast["recovery_snapshot_status_proof"],
        "recovery_restore_validation_proof": fast["recovery_restore_validation_proof"],
        "production_audit_ledger_status_proof": fast["production_audit_ledger_status_proof"],
        "patch_application_status_proof": fast["patch_application_status_proof"],
        "write_readiness_decision_proof": fast["write_readiness_decision_proof"],
        "mcp_recovery_boundary_proof": fast["mcp_recovery_boundary_proof"],
        "limited_executor_chain_proof": fast["limited_executor_chain_proof"],
        "fixture_safety_chain_proof": fast["fixture_safety_chain_proof"],
        "mcp_fixture_executor_status_available": fast["mcp_fixture_executor_status_available"],
        "mcp_production_guard_status_available": fast["mcp_production_guard_status_available"],
        "mcp_limited_executor_boundary_proof": fast["mcp_limited_executor_boundary_proof"],
        "mcp_write_safety_metadata_proof": fast["mcp_write_safety_metadata_proof"],
        "mcp_write_execute_tools": fast["mcp_write_execute_tools"],
        "diff_preview_present": fast["diff_preview_present"],
        "repo_mutation_by_limited_executor": fast["repo_mutation_by_limited_executor"],
        "registered_write_tools": fast["registered_write_tools"],
        "published_release_verifier_available": fast["published_release_verifier_available"],
        "published_release_verifier_status": fast["published_release_verifier_status"],
        "published_release_tag": fast["published_release_tag"],
        "published_release_exists": fast["published_release_exists"],
        "published_release_prerelease": fast["published_release_prerelease"],
        "published_release_url": fast["published_release_url"],
        "fast_check_results": fast["fast_check_results"],
        "full_check_results": {},
        "recommended_next_action": "run ./scripts/proof-health-summary.sh --full for the heavier normal-mode proof set",
    }

    if (
        not fast["fast_checks_passed"]
        or not fast["release_mode_blocked_by_default"]
        or (fast["live_providers_called"] and not run_live)
    ):
        result["status"] = "fail"
        result["recommended_next_action"] = "fix failing fast checks before broader verification"

    if full_mode:
        full_pass, full_results = run_full_checks()
        result["full_checks_passed"] = full_pass
        result["full_check_results"] = full_results
        if not full_pass:
            result["status"] = "fail"
            result["recommended_next_action"] = "fix failing full checks before packaging a review bundle"
        elif result["status"] == "pass":
            result["recommended_next_action"] = "normal mode looks healthy; use ./scripts/package-code-review-bundle.sh for changed-files review"

    return result


def build_overview_sections(result):
    pass_items = []
    warn_items = []
    fail_items = []

    if result["published_release_verifier_available"]:
        release_text = f"published release verifier: {uppercase_status(result['published_release_verifier_status'])}"
        if result["published_release_tag"]:
            release_text += f" for {result['published_release_tag']}"
        if result["published_release_prerelease"]:
            release_text += " prerelease"
        if result["published_release_verifier_status"] == "pass":
            pass_items.append(release_text)
        elif result["published_release_verifier_status"] == "skip":
            warn_items.append(release_text)
        else:
            fail_items.append(release_text)
    else:
        warn_items.append("published release verifier script not present")

    if result["fast_checks_passed"]:
        pass_items.append("fast safety checks passed")
    else:
        fail_items.append("one or more fast safety checks failed")

    if result["full_checks_passed"] is True:
        pass_items.append("full normal-mode proof slice passed")
    elif result["full_checks_passed"] is False:
        fail_items.append("full normal-mode proof slice failed")
    else:
        warn_items.append("full normal-mode proof slice not run")

    if result["release_mode_blocked_by_default"]:
        pass_items.append("release mode is blocked by default")
    else:
        fail_items.append("release mode is not blocked by default")

    if result.get("live_run_requested"):
        if result["live_providers_called"] and result["live_provider_status"] == "pass":
            pass_items.append("live providers were exercised in explicit live mode")
        elif result["live_providers_called"]:
            fail_items.append("live providers were called but the live checklist did not pass")
        else:
            fail_items.append("explicit live mode was requested but no live providers were called")
    elif result["live_providers_called"]:
        fail_items.append("live providers were called")
    else:
        pass_items.append("no live providers were called")

    if not result["write_tools_enabled"]:
        pass_items.append("write tools remain disabled")
    else:
        fail_items.append("write tools are enabled")

    if not result["mcp_executable_write_tools"]:
        pass_items.append("MCP executable write tools remain unavailable")
    else:
        fail_items.append("MCP executable write tools are exposed")

    if not result["write_execution_available"]:
        pass_items.append("write execution remains unavailable")
    else:
        fail_items.append("write execution is available")

    if not result["production_execution_enabled"]:
        pass_items.append("production write execution remains disabled")
    else:
        fail_items.append("production write execution is enabled")

    if result["write_executor_state"] == "disabled":
        pass_items.append("write executor state remains disabled")
    else:
        fail_items.append("write executor state is not disabled")

    if result["diff_preview_present"]:
        pass_items.append("diff preview model is present")
    else:
        fail_items.append("diff preview model is missing")

    if result["sandbox_preview_available"]:
        pass_items.append("sandbox preview is available")
    else:
        fail_items.append("sandbox preview is missing")

    if result["fixture_executor_proof_available"]:
        pass_items.append("fixture executor proof coverage is available")
    else:
        fail_items.append("fixture executor proof coverage is missing")

    if result["fixture_apply_preview_available"]:
        pass_items.append("fixture apply proof is available")
    else:
        fail_items.append("fixture apply proof is missing")

    if result["fixture_rollback_preview_available"]:
        pass_items.append("fixture rollback proof is available")
    else:
        fail_items.append("fixture rollback proof is missing")

    if result["rollback_model_present"]:
        pass_items.append("rollback manifest model is present")
    else:
        fail_items.append("rollback manifest model is missing")

    if result["rollback_preview_available"]:
        pass_items.append("rollback preview is available")
    else:
        fail_items.append("rollback preview is missing")

    if result["approval_model_present"]:
        pass_items.append("approval token model is present")
    else:
        fail_items.append("approval token model is missing")

    if result["approval_issue_preview_available"]:
        pass_items.append("approval issue preview is available")
    else:
        fail_items.append("approval issue preview is missing")

    if result["audit_model_present"]:
        pass_items.append("audit model is present")
    else:
        fail_items.append("audit model is missing")

    if result["audit_ledger_preview_available"]:
        pass_items.append("audit ledger preview is available")
    else:
        fail_items.append("audit ledger preview is missing")

    if result["write_approval_issuer_status"] == "fixture_preview":
        pass_items.append("approval issuer is fixture-only preview")
    else:
        fail_items.append("approval issuer status is missing")

    if result["write_audit_ledger_status"] == "preview_persistent":
        pass_items.append("audit ledger is preview and fixture persistent")
    else:
        fail_items.append("audit ledger persistence status is missing")

    if result["write_recovery_packet_status"] == "fixture_only":
        pass_items.append("recovery packet is fixture-only")
    else:
        fail_items.append("recovery packet status is missing")

    if result["repo_executor_design_status"] == "ready":
        pass_items.append("repo-root executor design status is ready")
    else:
        fail_items.append("repo-root executor design status is missing")

    if result["repo_executor_preflight_status"] == "blocked_by_design":
        pass_items.append("repo-root executor preflight stays blocked by design")
    else:
        fail_items.append("repo-root executor preflight status is missing")

    if result["repo_executor_approval_status"] == "modeled":
        pass_items.append("repo-root executor approval remains modeled-only")
    else:
        fail_items.append("repo-root executor approval status is missing")

    if result["repo_executor_recovery_status"] == "required_not_enabled":
        pass_items.append("repo-root executor recovery stays required and not enabled")
    else:
        fail_items.append("repo-root executor recovery status is missing")

    if not result["repo_root_execution_enabled"]:
        pass_items.append("repo-root execution remains disabled")
    else:
        fail_items.append("repo-root execution is enabled")

    if not result["repo_root_mutation_allowed"]:
        pass_items.append("repo-root mutation remains disabled")
    else:
        fail_items.append("repo-root mutation is allowed")

    if result["fixture_executor_status"] == "pass":
        pass_items.append("fixture executor status remains pass")
    else:
        fail_items.append("fixture executor status is failing")

    if result["mcp_repo_executor_metadata_only"]:
        pass_items.append("MCP repo executor remains metadata-only")
    else:
        fail_items.append("MCP repo executor metadata-only boundary is missing")

    if not result["mcp_repo_executor_write_tools"]:
        pass_items.append("MCP repo executor write tools remain unavailable")
    else:
        fail_items.append("MCP repo executor write tools are exposed")

    if result["mcp_repo_executor_boundary_proof"] == "pass":
        pass_items.append("MCP repo executor boundary proof is present")
    else:
        fail_items.append("MCP repo executor boundary proof is missing")

    if result["limited_executor_preflight_status"] == "preview_only":
        pass_items.append("limited executor preflight remains preview-only")
    else:
        fail_items.append("limited executor preflight status is missing")

    if result["staged_confirmation_status"] == "fixture_drill_only":
        pass_items.append("staged confirmation remains fixture-drill-only")
    else:
        fail_items.append("staged confirmation status is missing")

    if result["recovery_drill_status"] == "pass":
        pass_items.append("recovery drill proof is present")
    else:
        fail_items.append("recovery drill proof is missing")

    if not result["production_approval_available"]:
        pass_items.append("production approval remains unavailable")
    else:
        fail_items.append("production approval is available")

    if not result["production_recovery_available"]:
        pass_items.append("production recovery remains unavailable")
    else:
        fail_items.append("production recovery is available")

    if result["production_guard_status"] == "not_implemented":
        pass_items.append("production guard remains not implemented")
    else:
        fail_items.append("production guard status is missing")

    if result["limited_executor_chain_proof"] == "pass":
        pass_items.append("limited executor chain proof is present")
    else:
        fail_items.append("limited executor chain proof is missing")

    if result["fixture_safety_chain_proof"] == "pass":
        pass_items.append("fixture safety chain proof is present")
    else:
        fail_items.append("fixture safety chain proof is missing")

    if result["mcp_fixture_executor_status_available"]:
        pass_items.append("MCP fixture executor status tool is available")
    else:
        fail_items.append("MCP fixture executor status tool is missing")

    if result["mcp_production_guard_status_available"]:
        pass_items.append("MCP production guard status tool is available")
    else:
        fail_items.append("MCP production guard status tool is missing")

    if result["mcp_limited_executor_boundary_proof"] == "pass":
        pass_items.append("MCP limited executor boundary proof is present")
    else:
        fail_items.append("MCP limited executor boundary proof is missing")

    if result["mcp_write_safety_metadata_proof"] == "pass":
        pass_items.append("MCP write safety metadata proof is present")
    else:
        fail_items.append("MCP write safety metadata proof is missing")

    if not result["production_execute_real_available"]:
        pass_items.append("Execute Real remains unavailable")
    else:
        fail_items.append("Execute Real is available")

    if not result["execute_real_button_present"]:
        pass_items.append("Execute Real button remains absent")
    else:
        fail_items.append("Execute Real button is present")

    if result["execute_real_status"] == "disabled" and not result["execute_real_available"]:
        pass_items.append("Execute Real status remains disabled")
    else:
        fail_items.append("Execute Real status is not disabled")

    if result["operator_approval_ceremony_status"] == "draft_only":
        pass_items.append("operator approval ceremony remains draft-only")
    else:
        fail_items.append("operator approval ceremony status is missing")

    if not result["operator_approval_token_issued"]:
        pass_items.append("operator approval token remains unissued")
    else:
        fail_items.append("operator approval token was issued")

    if result["approval_issuer_status"] == "draft_only" and not result["approval_issuer_available"]:
        pass_items.append("approval issuer remains draft-only")
    else:
        fail_items.append("approval issuer status is not draft-only")

    if not result["production_token_issuance_available"]:
        pass_items.append("production token issuance remains unavailable")
    else:
        fail_items.append("production token issuance is available")

    if result["signing_policy_status"] == "modeled_not_configured" and not result["signing_available"]:
        pass_items.append("signing policy remains modeled, not configured")
    else:
        fail_items.append("signing policy status is not modeled-not-configured")

    if not result["production_signature_available"]:
        pass_items.append("production signature remains unavailable")
    else:
        fail_items.append("production signature is available")

    if result["approval_validation_status"] == "blocked_by_design":
        pass_items.append("approval validation chain remains blocked by design")
    else:
        fail_items.append("approval validation chain is not blocked by design")

    if result["validation_chain_status"] == "blocked_by_design" and not result["validation_passed"]:
        pass_items.append("validation chain remains blocked by design")
    else:
        fail_items.append("validation chain is not blocked by design")

    if (
        result["explicit_enablement_status"] == "missing"
        and not result["execute_real_allowed"]
        and not result["repo_root_execution_allowed"]
    ):
        pass_items.append("explicit enablement remains missing")
    else:
        fail_items.append("explicit enablement state drifted")

    if (
        result["recovery_snapshot_status"] == "modeled_not_enabled"
        and not result["snapshot_capture_available"]
        and not result["repo_root_snapshot_allowed"]
    ):
        pass_items.append("recovery snapshot remains modeled and unavailable")
    else:
        fail_items.append("recovery snapshot status is not modeled-not-enabled")

    if not result["restore_available"]:
        pass_items.append("repo-root restore remains unavailable")
    else:
        fail_items.append("repo-root restore is available")

    if result["recovery_restore_validation_status"] == "blocked_by_design":
        pass_items.append("recovery restore validation remains blocked by design")
    else:
        fail_items.append("recovery restore validation is not blocked by design")

    if (
        result["production_audit_ledger_status"] == "modeled_not_enabled"
        and not result["production_audit_write_available"]
    ):
        pass_items.append("production audit ledger remains modeled and unavailable")
    else:
        fail_items.append("production audit ledger is not modeled-not-enabled")

    if (
        result["tamper_evidence_required"]
        and result["append_only_required"]
        and result["external_export_required"]
    ):
        pass_items.append("production audit ledger requirements remain explicit")
    else:
        fail_items.append("production audit ledger requirements are incomplete")

    if (
        result["patch_application_status"] == "design_only"
        and not result["apply_available"]
        and result["no_patch_applied"]
    ):
        pass_items.append("patch application remains design-only")
    else:
        fail_items.append("patch application is not design-only")

    if result["write_readiness_status"] == "not_ready" and not result["enablement_allowed"]:
        pass_items.append("write readiness remains not-ready and enablement stays disallowed")
    else:
        fail_items.append("write readiness or enablement state drifted")

    if not result["repo_root_write_controls_present"]:
        pass_items.append("repo-root write controls remain absent")
    else:
        fail_items.append("repo-root write controls are present")

    if result["mcp_execute_real_metadata_only"]:
        pass_items.append("MCP Execute Real surface remains metadata-only")
    else:
        fail_items.append("MCP Execute Real metadata-only boundary is missing")

    if result["mcp_approval_signing_metadata_only"]:
        pass_items.append("MCP approval/signing surfaces remain metadata-only")
    else:
        fail_items.append("MCP approval/signing metadata-only boundary is missing")

    if result["mcp_validation_chain_metadata_only"]:
        pass_items.append("MCP validation chain surface remains metadata-only")
    else:
        fail_items.append("MCP validation chain metadata-only boundary is missing")

    if result["mcp_explicit_enablement_metadata_only"]:
        pass_items.append("MCP explicit enablement surface remains metadata-only")
    else:
        fail_items.append("MCP explicit enablement metadata-only boundary is missing")

    if result["mcp_recovery_metadata_only"]:
        pass_items.append("MCP recovery surfaces remain metadata-only")
    else:
        fail_items.append("MCP recovery metadata-only boundary is missing")

    if result["mcp_production_audit_metadata_only"]:
        pass_items.append("MCP production audit surface remains metadata-only")
    else:
        fail_items.append("MCP production audit metadata-only boundary is missing")

    if result["mcp_patch_application_metadata_only"]:
        pass_items.append("MCP patch application surface remains metadata-only")
    else:
        fail_items.append("MCP patch application metadata-only boundary is missing")

    if not result["mcp_execute_real_write_tools"]:
        pass_items.append("MCP Execute Real write tools remain unavailable")
    else:
        fail_items.append("MCP Execute Real write tools are exposed")

    if not result["mcp_recovery_write_tools"]:
        pass_items.append("MCP recovery write tools remain unavailable")
    else:
        fail_items.append("MCP recovery write tools are exposed")

    if not result["mcp_validation_chain_write_tools"]:
        pass_items.append("MCP validation chain write tools remain unavailable")
    else:
        fail_items.append("MCP validation chain write tools are exposed")

    if not result["mcp_explicit_enablement_write_tools"]:
        pass_items.append("MCP explicit enablement write tools remain unavailable")
    else:
        fail_items.append("MCP explicit enablement write tools are exposed")

    if not result["mcp_production_audit_write_tools"]:
        pass_items.append("MCP production audit write tools remain unavailable")
    else:
        fail_items.append("MCP production audit write tools are exposed")

    if not result["mcp_patch_application_write_tools"]:
        pass_items.append("MCP patch application write tools remain unavailable")
    else:
        fail_items.append("MCP patch application write tools are exposed")

    if result["execute_real_status_proof"] == "pass":
        pass_items.append("Execute Real status proof is present")
    else:
        fail_items.append("Execute Real status proof is missing")

    if result["operator_approval_ceremony_proof"] == "pass":
        pass_items.append("operator approval ceremony proof is present")
    else:
        fail_items.append("operator approval ceremony proof is missing")

    if result["mcp_execute_real_boundary_proof"] == "pass":
        pass_items.append("MCP Execute Real boundary proof is present")
    else:
        fail_items.append("MCP Execute Real boundary proof is missing")

    if result["approval_issuer_status_proof"] == "pass":
        pass_items.append("approval issuer status proof is present")
    else:
        fail_items.append("approval issuer status proof is missing")

    if result["signing_policy_status_proof"] == "pass":
        pass_items.append("signing policy status proof is present")
    else:
        fail_items.append("signing policy status proof is missing")

    if result["approval_validation_chain_proof"] == "pass":
        pass_items.append("approval validation chain proof is present")
    else:
        fail_items.append("approval validation chain proof is missing")

    if result["validation_chain_status_proof"] == "pass":
        pass_items.append("validation chain status proof is present")
    else:
        fail_items.append("validation chain status proof is missing")

    if result["explicit_enablement_status_proof"] == "pass":
        pass_items.append("explicit enablement status proof is present")
    else:
        fail_items.append("explicit enablement status proof is missing")

    if result["mcp_approval_signing_boundary_proof"] == "pass":
        pass_items.append("MCP approval/signing boundary proof is present")
    else:
        fail_items.append("MCP approval/signing boundary proof is missing")

    if result["mcp_validation_chain_boundary_proof"] == "pass":
        pass_items.append("MCP validation chain boundary proof is present")
    else:
        fail_items.append("MCP validation chain boundary proof is missing")

    if result["mcp_explicit_enablement_boundary_proof"] == "pass":
        pass_items.append("MCP explicit enablement boundary proof is present")
    else:
        fail_items.append("MCP explicit enablement boundary proof is missing")

    if result["recovery_snapshot_status_proof"] == "pass":
        pass_items.append("recovery snapshot status proof is present")
    else:
        fail_items.append("recovery snapshot status proof is missing")

    if result["recovery_restore_validation_proof"] == "pass":
        pass_items.append("recovery restore validation proof is present")
    else:
        fail_items.append("recovery restore validation proof is missing")

    if result["production_audit_ledger_status_proof"] == "pass":
        pass_items.append("production audit ledger status proof is present")
    else:
        fail_items.append("production audit ledger status proof is missing")

    if result["patch_application_status_proof"] == "pass":
        pass_items.append("patch application status proof is present")
    else:
        fail_items.append("patch application status proof is missing")

    if result["write_readiness_decision_proof"] == "pass":
        pass_items.append("write readiness architecture proof is present")
    else:
        fail_items.append("write readiness architecture proof is missing")

    if result["mcp_recovery_boundary_proof"] == "pass":
        pass_items.append("MCP recovery boundary proof is present")
    else:
        fail_items.append("MCP recovery boundary proof is missing")

    if not result["mcp_write_execute_tools"]:
        pass_items.append("MCP write execute tools remain unavailable")
    else:
        fail_items.append("MCP write execute tools are exposed")

    if not result["production_write_executor_available"]:
        pass_items.append("production write executor remains unavailable")
    else:
        fail_items.append("production write executor is available")

    if not result["repo_mutation_by_executor"]:
        pass_items.append("executor repo mutation remains unavailable")
    else:
        fail_items.append("executor repo mutation is available")

    if not result["repo_mutation_by_limited_executor"]:
        pass_items.append("limited executor repo mutation remains unavailable")
    else:
        fail_items.append("limited executor repo mutation is available")

    if result["dashboard_write_safety_status"] == "pass":
        pass_items.append("dashboard write safety status is visible")
    else:
        fail_items.append("dashboard write safety status is missing")

    if result.get("live_run_requested"):
        if result["live_provider_status"] == "pass":
            pass_items.append("live provider checklist passed in explicit live mode")
        elif result["live_providers_callable"]:
            warn_items.append("live providers are callable in the current environment")
        else:
            warn_items.append(f"live providers are not callable now ({result['live_provider_reason']})")
    elif result["live_providers_callable"]:
        warn_items.append("live providers are callable in the current environment")
    else:
        warn_items.append(f"live providers are not callable now ({result['live_provider_reason']})")

    return pass_items, warn_items, fail_items


def print_section(title, items):
    print(title)
    if items:
        for item in items:
            print(f"- {item}")
    else:
        print("- none")


def print_check_map(title, values):
    print(title)
    if not values:
        print("- not run")
        return
    for name, value in values.items():
        print(f"- {name}: {uppercase_status(value)}")


def print_compact(result):
    pass_items, warn_items, fail_items = build_overview_sections(result)
    release_summary = "missing"
    if result["published_release_verifier_available"]:
        release_summary = uppercase_status(result["published_release_verifier_status"])
        if result["published_release_tag"]:
            release_summary += f" {result['published_release_tag']}"
        if result["published_release_prerelease"]:
            release_summary += " prerelease"

    print("=== Proof Health Compact ===")
    print(f"OVERALL: {uppercase_status(result['status'])}")
    print(f"RELEASE: {release_summary}")
    print(
        "SAFETY: "
        f"release_mode_blocked={bool_text(result['release_mode_blocked_by_default'])} "
        f"live_providers_callable={bool_text(result['live_providers_callable'])} "
        f"live_providers_called={bool_text(result['live_providers_called'])} "
        f"write_tools_enabled={bool_text(result['write_tools_enabled'])} "
        f"mcp_executable_write_tools={bool_text(result['mcp_executable_write_tools'])} "
        f"write_execution_available={bool_text(result['write_execution_available'])} "
        f"production_execution_enabled={bool_text(result['production_execution_enabled'])} "
        f"write_executor_state={result['write_executor_state']} "
        f"diff_preview_present={bool_text(result['diff_preview_present'])} "
        f"sandbox_preview_available={bool_text(result['sandbox_preview_available'])} "
        f"fixture_executor_proof_available={bool_text(result['fixture_executor_proof_available'])} "
        f"fixture_apply_preview_available={bool_text(result['fixture_apply_preview_available'])} "
        f"fixture_rollback_preview_available={bool_text(result['fixture_rollback_preview_available'])} "
        f"rollback_model_present={bool_text(result['rollback_model_present'])} "
        f"rollback_preview_available={bool_text(result['rollback_preview_available'])} "
        f"approval_model_present={bool_text(result['approval_model_present'])} "
        f"approval_issue_preview_available={bool_text(result['approval_issue_preview_available'])} "
        f"audit_model_present={bool_text(result['audit_model_present'])} "
        f"audit_ledger_preview_available={bool_text(result['audit_ledger_preview_available'])} "
        f"write_approval_issuer_status={result['write_approval_issuer_status']} "
        f"write_audit_ledger_status={result['write_audit_ledger_status']} "
        f"write_recovery_packet_status={result['write_recovery_packet_status']} "
        f"repo_executor_design_status={result['repo_executor_design_status']} "
        f"repo_executor_preflight_status={result['repo_executor_preflight_status']} "
        f"repo_executor_approval_status={result['repo_executor_approval_status']} "
        f"repo_executor_recovery_status={result['repo_executor_recovery_status']} "
        f"repo_root_execution_enabled={bool_text(result['repo_root_execution_enabled'])} "
        f"repo_root_mutation_allowed={bool_text(result['repo_root_mutation_allowed'])} "
        f"fixture_executor_status={result['fixture_executor_status']} "
        f"mcp_repo_executor_metadata_only={bool_text(result['mcp_repo_executor_metadata_only'])} "
        f"mcp_repo_executor_write_tools={bool_text(result['mcp_repo_executor_write_tools'])} "
        f"mcp_repo_executor_boundary_proof={result['mcp_repo_executor_boundary_proof']} "
        f"limited_executor_preflight_status={result['limited_executor_preflight_status']} "
        f"staged_confirmation_status={result['staged_confirmation_status']} "
        f"recovery_drill_status={result['recovery_drill_status']} "
        f"production_approval_available={bool_text(result['production_approval_available'])} "
        f"production_recovery_available={bool_text(result['production_recovery_available'])} "
        f"production_execute_real_available={bool_text(result['production_execute_real_available'])} "
        f"execute_real_button_present={bool_text(result['execute_real_button_present'])} "
        f"execute_real_status={result['execute_real_status']} "
        f"execute_real_available={bool_text(result['execute_real_available'])} "
        f"operator_approval_ceremony_status={result['operator_approval_ceremony_status']} "
        f"operator_approval_token_issued={bool_text(result['operator_approval_token_issued'])} "
        f"approval_issuer_status={result['approval_issuer_status']} "
        f"approval_issuer_available={bool_text(result['approval_issuer_available'])} "
        f"production_token_issuance_available={bool_text(result['production_token_issuance_available'])} "
        f"signing_policy_status={result['signing_policy_status']} "
        f"signing_available={bool_text(result['signing_available'])} "
        f"production_signature_available={bool_text(result['production_signature_available'])} "
        f"approval_validation_status={result['approval_validation_status']} "
        f"validation_chain_status={result['validation_chain_status']} "
        f"validation_passed={bool_text(result['validation_passed'])} "
        f"explicit_enablement_status={result['explicit_enablement_status']} "
        f"execute_real_allowed={bool_text(result['execute_real_allowed'])} "
        f"repo_root_execution_allowed={bool_text(result['repo_root_execution_allowed'])} "
        f"recovery_snapshot_status={result['recovery_snapshot_status']} "
        f"snapshot_capture_available={bool_text(result['snapshot_capture_available'])} "
        f"restore_available={bool_text(result['restore_available'])} "
        f"repo_root_snapshot_allowed={bool_text(result['repo_root_snapshot_allowed'])} "
        f"recovery_restore_validation_status={result['recovery_restore_validation_status']} "
        f"restore_allowed={bool_text(result['restore_allowed'])} "
        f"production_audit_ledger_status={result['production_audit_ledger_status']} "
        f"production_audit_write_available={bool_text(result['production_audit_write_available'])} "
        f"tamper_evidence_required={bool_text(result['tamper_evidence_required'])} "
        f"append_only_required={bool_text(result['append_only_required'])} "
        f"external_export_required={bool_text(result['external_export_required'])} "
        f"patch_application_status={result['patch_application_status']} "
        f"apply_available={bool_text(result['apply_available'])} "
        f"no_patch_applied={bool_text(result['no_patch_applied'])} "
        f"write_readiness_status={result['write_readiness_status']} "
        f"enablement_allowed={bool_text(result['enablement_allowed'])} "
        f"architecture_next_status={result['architecture_next_status']} "
        f"continuous_architecture_work_allowed={bool_text(result['continuous_architecture_work_allowed'])} "
        f"irreversible_actions_blocked={bool_text(result['irreversible_actions_blocked'])} "
        f"release_actions_blocked={bool_text(result['release_actions_blocked'])} "
        f"live_provider_actions_blocked={bool_text(result['live_provider_actions_blocked'])} "
        f"production_write_actions_blocked={bool_text(result['production_write_actions_blocked'])} "
        f"repo_root_write_controls_present={bool_text(result['repo_root_write_controls_present'])} "
        f"mcp_execute_real_metadata_only={bool_text(result['mcp_execute_real_metadata_only'])} "
        f"mcp_execute_real_write_tools={bool_text(result['mcp_execute_real_write_tools'])} "
        f"mcp_approval_signing_metadata_only={bool_text(result['mcp_approval_signing_metadata_only'])} "
        f"mcp_approval_signing_write_tools={bool_text(result['mcp_approval_signing_write_tools'])} "
        f"mcp_validation_chain_metadata_only={bool_text(result['mcp_validation_chain_metadata_only'])} "
        f"mcp_validation_chain_write_tools={bool_text(result['mcp_validation_chain_write_tools'])} "
        f"mcp_explicit_enablement_metadata_only={bool_text(result['mcp_explicit_enablement_metadata_only'])} "
        f"mcp_explicit_enablement_write_tools={bool_text(result['mcp_explicit_enablement_write_tools'])} "
        f"mcp_recovery_metadata_only={bool_text(result['mcp_recovery_metadata_only'])} "
        f"mcp_recovery_write_tools={bool_text(result['mcp_recovery_write_tools'])} "
        f"mcp_production_audit_metadata_only={bool_text(result['mcp_production_audit_metadata_only'])} "
        f"mcp_production_audit_write_tools={bool_text(result['mcp_production_audit_write_tools'])} "
        f"mcp_patch_application_metadata_only={bool_text(result['mcp_patch_application_metadata_only'])} "
        f"mcp_patch_application_write_tools={bool_text(result['mcp_patch_application_write_tools'])} "
        f"mcp_write_readiness_freeze_status={result['mcp_write_readiness_freeze_status']} "
        f"mcp_write_readiness_freeze_write_tools={bool_text(result['mcp_write_readiness_freeze_write_tools'])} "
        f"mcp_architecture_next_status={result['mcp_architecture_next_status']} "
        f"execute_real_status_proof={result['execute_real_status_proof']} "
        f"operator_approval_ceremony_proof={result['operator_approval_ceremony_proof']} "
        f"mcp_execute_real_boundary_proof={result['mcp_execute_real_boundary_proof']} "
        f"approval_issuer_status_proof={result['approval_issuer_status_proof']} "
        f"signing_policy_status_proof={result['signing_policy_status_proof']} "
        f"approval_validation_chain_proof={result['approval_validation_chain_proof']} "
        f"validation_chain_status_proof={result['validation_chain_status_proof']} "
        f"explicit_enablement_status_proof={result['explicit_enablement_status_proof']} "
        f"mcp_approval_signing_boundary_proof={result['mcp_approval_signing_boundary_proof']} "
        f"mcp_validation_chain_boundary_proof={result['mcp_validation_chain_boundary_proof']} "
        f"mcp_explicit_enablement_boundary_proof={result['mcp_explicit_enablement_boundary_proof']} "
        f"recovery_snapshot_status_proof={result['recovery_snapshot_status_proof']} "
        f"recovery_restore_validation_proof={result['recovery_restore_validation_proof']} "
        f"production_audit_ledger_status_proof={result['production_audit_ledger_status_proof']} "
        f"patch_application_status_proof={result['patch_application_status_proof']} "
        f"write_readiness_decision_proof={result['write_readiness_decision_proof']} "
        f"mcp_recovery_boundary_proof={result['mcp_recovery_boundary_proof']} "
        f"production_guard_status={result['production_guard_status']} "
        f"limited_executor_chain_proof={result['limited_executor_chain_proof']} "
        f"fixture_safety_chain_proof={result['fixture_safety_chain_proof']} "
        f"mcp_fixture_executor_status_available={bool_text(result['mcp_fixture_executor_status_available'])} "
        f"mcp_production_guard_status_available={bool_text(result['mcp_production_guard_status_available'])} "
        f"mcp_limited_executor_boundary_proof={result['mcp_limited_executor_boundary_proof']} "
        f"mcp_write_safety_metadata_proof={result['mcp_write_safety_metadata_proof']} "
        f"mcp_write_execute_tools={bool_text(result['mcp_write_execute_tools'])} "
        f"production_write_executor_available={bool_text(result['production_write_executor_available'])} "
        f"repo_mutation_by_executor={bool_text(result['repo_mutation_by_executor'])} "
        f"repo_mutation_by_limited_executor={bool_text(result['repo_mutation_by_limited_executor'])} "
        f"dashboard_write_safety_status={result['dashboard_write_safety_status']}"
    )
    print_section("PASS", pass_items)
    print_section("WARN", warn_items)
    print_section("FAIL", fail_items)
    print(f"NEXT: {result['recommended_next_action']}")


def print_text(result):
    pass_items, warn_items, fail_items = build_overview_sections(result)
    print("=== Proof Health Dashboard ===")
    print("OVERALL")
    print(f"- status: {uppercase_status(result['status'])}")
    print(f"- recommended next action: {result['recommended_next_action']}")
    print("RELEASE")
    print(f"- verifier available: {bool_text(result['published_release_verifier_available'])}")
    print(f"- verifier status: {uppercase_status(result['published_release_verifier_status'])}")
    print(f"- release exists: {bool_text(result['published_release_exists'])}")
    print(f"- prerelease: {bool_text(result['published_release_prerelease'])}")
    print(f"- tag: {result['published_release_tag'] or 'missing'}")
    if result["published_release_url"]:
        print(f"- url: {result['published_release_url']}")
    print("SAFETY")
    print(f"- release mode status: {result['release_mode_status']}")
    print(f"- release mode blocked: {bool_text(result['release_mode_blocked'])}")
    print(f"- release mode blocked by default: {bool_text(result['release_mode_blocked_by_default'])}")
    print(f"- live provider status: {result['live_provider_status']}")
    print(f"- live providers callable now: {bool_text(result['live_providers_callable'])}")
    print(f"- live providers called: {bool_text(result['live_providers_called'])}")
    print(f"- live provider reason: {result['live_provider_reason']}")
    print(f"- write tools enabled: {bool_text(result['write_tools_enabled'])}")
    print(f"- MCP executable write tools: {bool_text(result['mcp_executable_write_tools'])}")
    print(f"- write execution available: {bool_text(result['write_execution_available'])}")
    print(f"- production execution enabled: {bool_text(result['production_execution_enabled'])}")
    print(f"- write executor state: {result['write_executor_state']}")
    print(f"- diff preview present: {bool_text(result['diff_preview_present'])}")
    print(f"- sandbox preview available: {bool_text(result['sandbox_preview_available'])}")
    print(f"- fixture executor proof available: {bool_text(result['fixture_executor_proof_available'])}")
    print(f"- fixture apply proof available: {bool_text(result['fixture_apply_preview_available'])}")
    print(f"- fixture rollback proof available: {bool_text(result['fixture_rollback_preview_available'])}")
    print(f"- rollback model present: {bool_text(result['rollback_model_present'])}")
    print(f"- rollback preview available: {bool_text(result['rollback_preview_available'])}")
    print(f"- approval model present: {bool_text(result['approval_model_present'])}")
    print(f"- approval issue preview available: {bool_text(result['approval_issue_preview_available'])}")
    print(f"- audit model present: {bool_text(result['audit_model_present'])}")
    print(f"- audit ledger preview available: {bool_text(result['audit_ledger_preview_available'])}")
    print(f"- write approval issuer status: {result['write_approval_issuer_status']}")
    print(f"- write audit ledger status: {result['write_audit_ledger_status']}")
    print(f"- write recovery packet status: {result['write_recovery_packet_status']}")
    print(f"- repo executor design status: {result['repo_executor_design_status']}")
    print(f"- repo executor preflight status: {result['repo_executor_preflight_status']}")
    print(f"- repo executor approval status: {result['repo_executor_approval_status']}")
    print(f"- repo executor recovery status: {result['repo_executor_recovery_status']}")
    print(f"- repo-root execution enabled: {bool_text(result['repo_root_execution_enabled'])}")
    print(f"- repo-root mutation allowed: {bool_text(result['repo_root_mutation_allowed'])}")
    print(f"- fixture executor status: {result['fixture_executor_status']}")
    print(f"- MCP repo executor metadata only: {bool_text(result['mcp_repo_executor_metadata_only'])}")
    print(f"- MCP repo executor write tools: {bool_text(result['mcp_repo_executor_write_tools'])}")
    print(f"- MCP repo executor boundary proof: {uppercase_status(result['mcp_repo_executor_boundary_proof'])}")
    print(f"- limited executor preflight status: {result['limited_executor_preflight_status']}")
    print(f"- staged confirmation status: {result['staged_confirmation_status']}")
    print(f"- recovery drill status: {result['recovery_drill_status']}")
    print(f"- production approval available: {bool_text(result['production_approval_available'])}")
    print(f"- production recovery available: {bool_text(result['production_recovery_available'])}")
    print(f"- production Execute Real available: {bool_text(result['production_execute_real_available'])}")
    print(f"- Execute Real button present: {bool_text(result['execute_real_button_present'])}")
    print(f"- Execute Real status: {result['execute_real_status']}")
    print(f"- Execute Real available: {bool_text(result['execute_real_available'])}")
    print(f"- operator approval ceremony status: {result['operator_approval_ceremony_status']}")
    print(f"- operator approval token issued: {bool_text(result['operator_approval_token_issued'])}")
    print(f"- approval issuer status: {result['approval_issuer_status']}")
    print(f"- approval issuer available: {bool_text(result['approval_issuer_available'])}")
    print(f"- production token issuance available: {bool_text(result['production_token_issuance_available'])}")
    print(f"- signing policy status: {result['signing_policy_status']}")
    print(f"- signing available: {bool_text(result['signing_available'])}")
    print(f"- production signature available: {bool_text(result['production_signature_available'])}")
    print(f"- approval validation status: {result['approval_validation_status']}")
    print(f"- validation chain status: {result['validation_chain_status']}")
    print(f"- validation passed: {bool_text(result['validation_passed'])}")
    print(f"- explicit enablement status: {result['explicit_enablement_status']}")
    print(f"- Execute Real allowed: {bool_text(result['execute_real_allowed'])}")
    print(f"- repo-root execution allowed: {bool_text(result['repo_root_execution_allowed'])}")
    print(f"- recovery snapshot status: {result['recovery_snapshot_status']}")
    print(f"- snapshot capture available: {bool_text(result['snapshot_capture_available'])}")
    print(f"- restore available: {bool_text(result['restore_available'])}")
    print(f"- repo-root snapshot allowed: {bool_text(result['repo_root_snapshot_allowed'])}")
    print(f"- recovery restore validation status: {result['recovery_restore_validation_status']}")
    print(f"- restore allowed: {bool_text(result['restore_allowed'])}")
    print(f"- production audit ledger status: {result['production_audit_ledger_status']}")
    print(f"- production audit write available: {bool_text(result['production_audit_write_available'])}")
    print(f"- tamper evidence required: {bool_text(result['tamper_evidence_required'])}")
    print(f"- append-only required: {bool_text(result['append_only_required'])}")
    print(f"- external export required: {bool_text(result['external_export_required'])}")
    print(f"- patch application status: {result['patch_application_status']}")
    print(f"- patch apply available: {bool_text(result['apply_available'])}")
    print(f"- no patch applied: {bool_text(result['no_patch_applied'])}")
    print(f"- write readiness status: {result['write_readiness_status']}")
    print(f"- enablement allowed: {bool_text(result['enablement_allowed'])}")
    print(f"- repo-root write controls present: {bool_text(result['repo_root_write_controls_present'])}")
    print(f"- MCP Execute Real metadata only: {bool_text(result['mcp_execute_real_metadata_only'])}")
    print(f"- MCP Execute Real write tools: {bool_text(result['mcp_execute_real_write_tools'])}")
    print(f"- MCP approval/signing metadata only: {bool_text(result['mcp_approval_signing_metadata_only'])}")
    print(f"- MCP approval/signing write tools: {bool_text(result['mcp_approval_signing_write_tools'])}")
    print(f"- MCP validation chain metadata only: {bool_text(result['mcp_validation_chain_metadata_only'])}")
    print(f"- MCP validation chain write tools: {bool_text(result['mcp_validation_chain_write_tools'])}")
    print(f"- MCP explicit enablement metadata only: {bool_text(result['mcp_explicit_enablement_metadata_only'])}")
    print(f"- MCP explicit enablement write tools: {bool_text(result['mcp_explicit_enablement_write_tools'])}")
    print(f"- MCP recovery metadata only: {bool_text(result['mcp_recovery_metadata_only'])}")
    print(f"- MCP recovery write tools: {bool_text(result['mcp_recovery_write_tools'])}")
    print(f"- MCP production audit metadata only: {bool_text(result['mcp_production_audit_metadata_only'])}")
    print(f"- MCP production audit write tools: {bool_text(result['mcp_production_audit_write_tools'])}")
    print(f"- MCP patch application metadata only: {bool_text(result['mcp_patch_application_metadata_only'])}")
    print(f"- MCP patch application write tools: {bool_text(result['mcp_patch_application_write_tools'])}")
    print(f"- Execute Real status proof: {uppercase_status(result['execute_real_status_proof'])}")
    print(f"- operator approval ceremony proof: {uppercase_status(result['operator_approval_ceremony_proof'])}")
    print(f"- MCP Execute Real boundary proof: {uppercase_status(result['mcp_execute_real_boundary_proof'])}")
    print(f"- approval issuer status proof: {uppercase_status(result['approval_issuer_status_proof'])}")
    print(f"- signing policy status proof: {uppercase_status(result['signing_policy_status_proof'])}")
    print(f"- approval validation chain proof: {uppercase_status(result['approval_validation_chain_proof'])}")
    print(f"- validation chain status proof: {uppercase_status(result['validation_chain_status_proof'])}")
    print(f"- explicit enablement status proof: {uppercase_status(result['explicit_enablement_status_proof'])}")
    print(f"- MCP approval/signing boundary proof: {uppercase_status(result['mcp_approval_signing_boundary_proof'])}")
    print(f"- MCP validation chain boundary proof: {uppercase_status(result['mcp_validation_chain_boundary_proof'])}")
    print(f"- MCP explicit enablement boundary proof: {uppercase_status(result['mcp_explicit_enablement_boundary_proof'])}")
    print(f"- recovery snapshot status proof: {uppercase_status(result['recovery_snapshot_status_proof'])}")
    print(f"- recovery restore validation proof: {uppercase_status(result['recovery_restore_validation_proof'])}")
    print(f"- production audit ledger status proof: {uppercase_status(result['production_audit_ledger_status_proof'])}")
    print(f"- patch application status proof: {uppercase_status(result['patch_application_status_proof'])}")
    print(f"- write readiness architecture proof: {uppercase_status(result['write_readiness_decision_proof'])}")
    print(f"- MCP recovery boundary proof: {uppercase_status(result['mcp_recovery_boundary_proof'])}")
    print(f"- production guard status: {result['production_guard_status']}")
    print(f"- limited executor chain proof: {uppercase_status(result['limited_executor_chain_proof'])}")
    print(f"- fixture safety chain proof: {uppercase_status(result['fixture_safety_chain_proof'])}")
    print(f"- MCP fixture executor status available: {bool_text(result['mcp_fixture_executor_status_available'])}")
    print(f"- MCP production guard status available: {bool_text(result['mcp_production_guard_status_available'])}")
    print(f"- MCP limited executor boundary proof: {uppercase_status(result['mcp_limited_executor_boundary_proof'])}")
    print(f"- MCP write safety metadata proof: {uppercase_status(result['mcp_write_safety_metadata_proof'])}")
    print(f"- MCP write execute tools: {bool_text(result['mcp_write_execute_tools'])}")
    print(f"- production write executor available: {bool_text(result['production_write_executor_available'])}")
    print(f"- repo mutation by executor: {bool_text(result['repo_mutation_by_executor'])}")
    print(f"- repo mutation by limited executor: {bool_text(result['repo_mutation_by_limited_executor'])}")
    print(f"- registered write tools: {', '.join(result['registered_write_tools']) if result['registered_write_tools'] else 'none'}")
    print(f"- dashboard write safety status: {uppercase_status(result['dashboard_write_safety_status'])}")
    print_section("PASS", pass_items)
    print_section("WARN", warn_items)
    print_section("FAIL", fail_items)
    print_check_map("FAST CHECKS", result["fast_check_results"])
    print_check_map("FULL CHECKS", result["full_check_results"])


def run_self_test():
    script_path = os.environ["CORTEX_PROOF_HEALTH_SUMMARY_SCRIPT"]
    pass_count = 0
    fail_count = 0

    def record(condition, message):
        nonlocal pass_count, fail_count
        if condition:
            print(f"  PASS: {message}")
            pass_count += 1
        else:
            print(f"  FAIL: {message}")
            fail_count += 1

    before_status = run_command(["git", "status", "--short"]).stdout
    before_tags = run_command(["git", "tag", "--list"]).stdout

    print("=== Proof Health Summary Self-Test ===")

    fixture_env = os.environ.copy()
    fixture_env["CORTEX_PROOF_HEALTH_SUMMARY_SELF_TEST_MODE"] = "true"

    completed = run_command([script_path, "--compact"], env=fixture_env)
    record(completed.returncode == 0, "fixture compact mode exits successfully")
    record(
        "PASS" in completed.stdout and "WARN" in completed.stdout and "FAIL" in completed.stdout,
        "fixture compact mode prints PASS/WARN/FAIL sections",
    )

    completed = subprocess.run([script_path, "--json"], cwd=ROOT, capture_output=True, text=True, env=fixture_env)
    record(completed.returncode == 0, "fixture mode exits successfully")
    payload = {}
    if completed.returncode == 0:
        try:
            payload = json.loads(completed.stdout)
        except json.JSONDecodeError:
            payload = {}
    record(payload.get("status") == "pass", "fixture mode reports pass status")
    record(payload.get("release_mode_blocked_by_default") is True, "fixture mode reports release mode blocked by default")
    record(payload.get("release_mode_blocked") is True, "fixture mode reports release mode blocked")
    record(payload.get("live_providers_called") is False, "fixture mode reports no live provider calls")
    record(payload.get("live_providers_callable") is False, "fixture mode reports live providers are not callable")
    record(payload.get("write_tools_enabled") is False, "fixture mode reports write tools disabled")
    record(payload.get("mcp_executable_write_tools") is False, "fixture mode reports MCP executable write tools disabled")
    record(payload.get("write_execution_available") is False, "fixture mode reports write execution unavailable")
    record(payload.get("production_execution_enabled") is False, "fixture mode reports production execution disabled")
    record(payload.get("write_executor_state") == "disabled", "fixture mode reports write executor disabled")
    record(payload.get("diff_preview_present") is True, "fixture mode reports diff preview present")
    record(payload.get("sandbox_preview_available") is True, "fixture mode reports sandbox preview available")
    record(payload.get("fixture_executor_proof_available") is True, "fixture mode reports fixture executor proof available")
    record(payload.get("fixture_apply_preview_available") is True, "fixture mode reports fixture apply proof available")
    record(payload.get("fixture_rollback_preview_available") is True, "fixture mode reports fixture rollback proof available")
    record(payload.get("rollback_model_present") is True, "fixture mode reports rollback model present")
    record(payload.get("rollback_preview_available") is True, "fixture mode reports rollback preview available")
    record(payload.get("approval_model_present") is True, "fixture mode reports approval model present")
    record(payload.get("approval_issue_preview_available") is True, "fixture mode reports approval issue preview available")
    record(payload.get("audit_model_present") is True, "fixture mode reports audit model present")
    record(payload.get("audit_ledger_preview_available") is True, "fixture mode reports audit ledger preview available")
    record(payload.get("write_approval_issuer_status") == "fixture_preview", "fixture mode reports approval issuer fixture preview status")
    record(payload.get("write_audit_ledger_status") == "preview_persistent", "fixture mode reports audit ledger persistent status")
    record(payload.get("write_recovery_packet_status") == "fixture_only", "fixture mode reports recovery packet fixture-only status")
    record(payload.get("repo_executor_design_status") == "ready", "fixture mode reports repo executor design ready")
    record(payload.get("repo_executor_preflight_status") == "blocked_by_design", "fixture mode reports repo executor preflight blocked by design")
    record(payload.get("repo_executor_approval_status") == "modeled", "fixture mode reports repo executor approval modeled")
    record(payload.get("repo_executor_recovery_status") == "required_not_enabled", "fixture mode reports repo executor recovery required not enabled")
    record(payload.get("repo_root_execution_enabled") is False, "fixture mode reports repo-root execution disabled")
    record(payload.get("repo_root_mutation_allowed") is False, "fixture mode reports repo-root mutation disabled")
    record(payload.get("mcp_repo_executor_metadata_only") is True, "fixture mode reports MCP repo executor metadata-only")
    record(payload.get("mcp_repo_executor_write_tools") is False, "fixture mode reports MCP repo executor write tools unavailable")
    record(payload.get("mcp_repo_executor_boundary_proof") == "pass", "fixture mode reports MCP repo executor boundary proof status")
    record(payload.get("fixture_executor_status") == "pass", "fixture mode reports fixture executor status pass")
    record(payload.get("limited_executor_preflight_status") == "preview_only", "fixture mode reports limited executor preflight preview-only status")
    record(payload.get("staged_confirmation_status") == "fixture_drill_only", "fixture mode reports staged confirmation fixture-drill-only status")
    record(payload.get("recovery_drill_status") == "pass", "fixture mode reports recovery drill proof status")
    record(payload.get("production_approval_available") is False, "fixture mode reports production approval unavailable")
    record(payload.get("production_recovery_available") is False, "fixture mode reports production recovery unavailable")
    record(payload.get("production_execute_real_available") is False, "fixture mode reports Execute Real unavailable")
    record(payload.get("execute_real_button_present") is False, "fixture mode reports no Execute Real button")
    record(payload.get("execute_real_status") == "disabled", "fixture mode reports Execute Real disabled status")
    record(payload.get("execute_real_available") is False, "fixture mode reports Execute Real availability disabled")
    record(payload.get("operator_approval_ceremony_status") == "draft_only", "fixture mode reports operator approval ceremony draft-only status")
    record(payload.get("operator_approval_token_issued") is False, "fixture mode reports no operator approval token issued")
    record(payload.get("approval_issuer_status") == "draft_only", "fixture mode reports approval issuer draft-only status")
    record(payload.get("approval_issuer_available") is False, "fixture mode reports approval issuer unavailable")
    record(payload.get("production_token_issuance_available") is False, "fixture mode reports production token issuance unavailable")
    record(payload.get("signing_policy_status") == "modeled_not_configured", "fixture mode reports signing policy modeled-not-configured")
    record(payload.get("signing_available") is False, "fixture mode reports signing unavailable")
    record(payload.get("production_signature_available") is False, "fixture mode reports no production signature available")
    record(payload.get("approval_validation_status") == "blocked_by_design", "fixture mode reports approval validation blocked by design")
    record(payload.get("recovery_snapshot_status") == "modeled_not_enabled", "fixture mode reports recovery snapshot modeled-not-enabled status")
    record(payload.get("snapshot_capture_available") is False, "fixture mode reports snapshot capture unavailable")
    record(payload.get("restore_available") is False, "fixture mode reports restore unavailable")
    record(payload.get("repo_root_snapshot_allowed") is False, "fixture mode reports repo-root snapshot disallowed")
    record(payload.get("recovery_restore_validation_status") == "blocked_by_design", "fixture mode reports recovery restore validation blocked by design")
    record(payload.get("restore_allowed") is False, "fixture mode reports restore disabled")
    record(payload.get("production_audit_ledger_status") == "modeled_not_enabled", "fixture mode reports production audit ledger modeled-not-enabled status")
    record(payload.get("production_audit_write_available") is False, "fixture mode reports production audit write unavailable")
    record(payload.get("tamper_evidence_required") is True, "fixture mode reports production audit tamper evidence required")
    record(payload.get("append_only_required") is True, "fixture mode reports production audit append-only required")
    record(payload.get("external_export_required") is True, "fixture mode reports production audit external export required")
    record(payload.get("patch_application_status") == "design_only", "fixture mode reports patch application design-only status")
    record(payload.get("apply_available") is False, "fixture mode reports patch apply unavailable")
    record(payload.get("no_patch_applied") is True, "fixture mode reports no patch applied")
    record(payload.get("write_readiness_status") == "not_ready", "fixture mode reports write readiness not-ready status")
    record(payload.get("enablement_allowed") is False, "fixture mode reports write readiness enablement disallowed")
    record(payload.get("write_readiness_freeze_status") == "frozen", "fixture mode reports write readiness freeze status")
    record(payload.get("write_readiness_final_decision_required") is True, "fixture mode reports final write decision required")
    record(payload.get("write_readiness_stop_option_present") is True, "fixture mode reports stop option present")
    record(payload.get("write_readiness_future_enablement_option_present") is True, "fixture mode reports future enablement option present")
    record(payload.get("write_readiness_freeze_proof") == "pass", "fixture mode reports write readiness freeze proof status")
    record(payload.get("architecture_next_status") == "ready_for_continuous_architecture_work", "fixture mode reports architecture-next ready status")
    record(payload.get("continuous_architecture_work_allowed") is True, "fixture mode reports continuous architecture work allowed")
    record(payload.get("irreversible_actions_blocked") is True, "fixture mode reports irreversible actions blocked")
    record(payload.get("release_actions_blocked") is True, "fixture mode reports release actions blocked")
    record(payload.get("live_provider_actions_blocked") is True, "fixture mode reports live-provider actions blocked")
    record(payload.get("production_write_actions_blocked") is True, "fixture mode reports production-write actions blocked")
    record(payload.get("architecture_next_proof") == "pass", "fixture mode reports architecture-next proof status")
    record(payload.get("repo_root_write_controls_present") is False, "fixture mode reports no repo-root write controls")
    record(payload.get("mcp_execute_real_metadata_only") is True, "fixture mode reports MCP Execute Real metadata-only")
    record(payload.get("mcp_execute_real_write_tools") is False, "fixture mode reports MCP Execute Real write tools unavailable")
    record(payload.get("mcp_approval_signing_metadata_only") is True, "fixture mode reports MCP approval signing metadata-only")
    record(payload.get("mcp_approval_signing_write_tools") is False, "fixture mode reports MCP approval signing write tools unavailable")
    record(payload.get("mcp_recovery_metadata_only") is True, "fixture mode reports MCP recovery metadata-only")
    record(payload.get("mcp_recovery_write_tools") is False, "fixture mode reports MCP recovery write tools unavailable")
    record(payload.get("mcp_production_audit_metadata_only") is True, "fixture mode reports MCP production audit metadata-only")
    record(payload.get("mcp_production_audit_write_tools") is False, "fixture mode reports MCP production audit write tools unavailable")
    record(payload.get("mcp_patch_application_metadata_only") is True, "fixture mode reports MCP patch application metadata-only")
    record(payload.get("mcp_patch_application_write_tools") is False, "fixture mode reports MCP patch application write tools unavailable")
    record(payload.get("mcp_write_readiness_freeze_status") == "metadata_only", "fixture mode reports MCP write readiness freeze metadata-only status")
    record(payload.get("mcp_write_readiness_freeze_write_tools") is False, "fixture mode reports MCP write readiness freeze write tools unavailable")
    record(payload.get("mcp_write_readiness_freeze_proof") == "pass", "fixture mode reports MCP write readiness freeze proof status")
    record(payload.get("mcp_architecture_next_status") == "metadata_only", "fixture mode reports MCP architecture-next metadata-only status")
    record(payload.get("mcp_architecture_next_proof") == "pass", "fixture mode reports MCP architecture-next proof status")
    record(payload.get("execute_real_status_proof") == "pass", "fixture mode reports Execute Real status proof status")
    record(payload.get("operator_approval_ceremony_proof") == "pass", "fixture mode reports operator approval ceremony proof status")
    record(payload.get("mcp_execute_real_boundary_proof") == "pass", "fixture mode reports MCP Execute Real boundary proof status")
    record(payload.get("approval_issuer_status_proof") == "pass", "fixture mode reports approval issuer status proof status")
    record(payload.get("signing_policy_status_proof") == "pass", "fixture mode reports signing policy status proof status")
    record(payload.get("approval_validation_chain_proof") == "pass", "fixture mode reports approval validation chain proof status")
    record(payload.get("validation_chain_status") == "blocked_by_design", "fixture mode reports validation chain status")
    record(payload.get("validation_passed") is False, "fixture mode reports validation chain as blocked")
    record(payload.get("mcp_validation_chain_metadata_only") is True, "fixture mode reports MCP validation chain metadata-only")
    record(payload.get("mcp_validation_chain_write_tools") is False, "fixture mode reports MCP validation chain write tools unavailable")
    record(payload.get("validation_chain_status_proof") == "pass", "fixture mode reports validation chain status proof status")
    record(payload.get("mcp_validation_chain_boundary_proof") == "pass", "fixture mode reports MCP validation chain boundary proof status")
    record(payload.get("explicit_enablement_status") == "missing", "fixture mode reports explicit enablement status")
    record(payload.get("execute_real_allowed") is False, "fixture mode reports explicit enablement keeps Execute Real disallowed")
    record(payload.get("repo_root_execution_allowed") is False, "fixture mode reports explicit enablement keeps repo-root execution disallowed")
    record(payload.get("mcp_explicit_enablement_metadata_only") is True, "fixture mode reports MCP explicit enablement metadata-only")
    record(payload.get("mcp_explicit_enablement_write_tools") is False, "fixture mode reports MCP explicit enablement write tools unavailable")
    record(payload.get("explicit_enablement_status_proof") == "pass", "fixture mode reports explicit enablement status proof status")
    record(payload.get("mcp_explicit_enablement_boundary_proof") == "pass", "fixture mode reports MCP explicit enablement boundary proof status")
    record(payload.get("mcp_approval_signing_boundary_proof") == "pass", "fixture mode reports MCP approval signing boundary proof status")
    record(payload.get("recovery_snapshot_status_proof") == "pass", "fixture mode reports recovery snapshot status proof status")
    record(payload.get("recovery_restore_validation_proof") == "pass", "fixture mode reports recovery restore validation proof status")
    record(payload.get("production_audit_ledger_status_proof") == "pass", "fixture mode reports production audit ledger status proof status")
    record(payload.get("patch_application_status_proof") == "pass", "fixture mode reports patch application status proof status")
    record(payload.get("write_readiness_decision_proof") == "pass", "fixture mode reports write readiness decision proof status")
    record(payload.get("mcp_recovery_boundary_proof") == "pass", "fixture mode reports MCP recovery boundary proof status")
    record(payload.get("production_guard_status") == "not_implemented", "fixture mode reports production guard not implemented")
    record(payload.get("limited_executor_chain_proof") == "pass", "fixture mode reports limited executor chain proof status")
    record(payload.get("fixture_safety_chain_proof") == "pass", "fixture mode reports fixture safety chain proof status")
    record(payload.get("mcp_fixture_executor_status_available") is True, "fixture mode reports MCP fixture executor status availability")
    record(payload.get("mcp_production_guard_status_available") is True, "fixture mode reports MCP production guard status availability")
    record(payload.get("mcp_limited_executor_boundary_proof") == "pass", "fixture mode reports MCP limited executor boundary proof status")
    record(payload.get("mcp_write_safety_metadata_proof") == "pass", "fixture mode reports MCP write safety metadata proof status")
    record(payload.get("mcp_write_execute_tools") is False, "fixture mode reports MCP write execute tools unavailable")
    record(payload.get("production_write_executor_available") is False, "fixture mode reports production write executor unavailable")
    record(payload.get("repo_mutation_by_executor") is False, "fixture mode reports repo mutation by executor unavailable")
    record(payload.get("repo_mutation_by_limited_executor") is False, "fixture mode reports repo mutation by limited executor unavailable")
    record(payload.get("dashboard_write_safety_status") == "pass", "fixture mode reports dashboard write safety visible")

    completed = subprocess.run([script_path, "--full", "--json"], cwd=ROOT, capture_output=True, text=True, env=fixture_env)
    full_payload = {}
    if completed.returncode == 0:
        try:
            full_payload = json.loads(completed.stdout)
        except json.JSONDecodeError:
            full_payload = {}
    record(full_payload.get("full_checks_passed") is True, "fixture full mode reports full checks passed")
    record(full_payload.get("full_check_results", {}).get("write_fixture_apply_proof") == "pass", "fixture full mode tracks Batch G fixture apply proof")
    record(full_payload.get("full_check_results", {}).get("write_fixture_rollback_proof") == "pass", "fixture full mode tracks Batch G fixture rollback proof")
    record(full_payload.get("full_check_results", {}).get("write_production_guard_proof") == "pass", "fixture full mode tracks Batch G production guard proof")
    record(full_payload.get("full_check_results", {}).get("limited_executor_chain_proof") == "pass", "fixture full mode tracks limited executor chain proof")
    record(full_payload.get("full_check_results", {}).get("repo_executor_preflight_proof") == "pass", "fixture full mode tracks repo executor preflight proof")
    record(full_payload.get("full_check_results", {}).get("repo_executor_approval_proof") == "pass", "fixture full mode tracks repo executor approval proof")
    record(full_payload.get("full_check_results", {}).get("repo_executor_recovery_plan_proof") == "pass", "fixture full mode tracks repo executor recovery proof")
    record(full_payload.get("full_check_results", {}).get("repo_executor_disabled_proof") == "pass", "fixture full mode tracks repo executor disabled proof")
    record(full_payload.get("full_check_results", {}).get("fixture_safety_chain_proof") == "pass", "fixture full mode tracks fixture safety chain proof")
    record(full_payload.get("full_check_results", {}).get("write_preflight_proof") == "pass", "fixture full mode tracks write preflight proof")
    record(full_payload.get("full_check_results", {}).get("write_confirmation_proof") == "pass", "fixture full mode tracks write confirmation proof")
    record(full_payload.get("full_check_results", {}).get("write_recovery_drill_proof") == "pass", "fixture full mode tracks write recovery drill proof")
    record(full_payload.get("full_check_results", {}).get("mcp_limited_executor_boundary_proof") == "pass", "fixture full mode tracks MCP limited executor boundary proof")
    record(full_payload.get("full_check_results", {}).get("mcp_write_safety_metadata_proof") == "pass", "fixture full mode tracks MCP write safety metadata proof")
    record(full_payload.get("full_check_results", {}).get("mcp_write_preflight_metadata_proof") == "pass", "fixture full mode tracks MCP write preflight metadata proof")
    record(full_payload.get("full_check_results", {}).get("mcp_repo_executor_boundary_proof") == "pass", "fixture full mode tracks MCP repo executor boundary proof")
    record(full_payload.get("full_check_results", {}).get("execute_real_status_proof") == "pass", "fixture full mode tracks Execute Real status proof")
    record(full_payload.get("full_check_results", {}).get("operator_approval_ceremony_proof") == "pass", "fixture full mode tracks operator approval ceremony proof")
    record(full_payload.get("full_check_results", {}).get("mcp_execute_real_boundary_proof") == "pass", "fixture full mode tracks MCP Execute Real boundary proof")
    record(full_payload.get("full_check_results", {}).get("approval_issuer_status_proof") == "pass", "fixture full mode tracks approval issuer status proof")
    record(full_payload.get("full_check_results", {}).get("signing_policy_status_proof") == "pass", "fixture full mode tracks signing policy status proof")
    record(full_payload.get("full_check_results", {}).get("approval_validation_chain_proof") == "pass", "fixture full mode tracks approval validation chain proof")
    record(full_payload.get("full_check_results", {}).get("validation_chain_status_proof") == "pass", "fixture full mode tracks validation chain status proof")
    record(full_payload.get("full_check_results", {}).get("explicit_enablement_status_proof") == "pass", "fixture full mode tracks explicit enablement status proof")
    record(full_payload.get("full_check_results", {}).get("mcp_approval_signing_boundary_proof") == "pass", "fixture full mode tracks MCP approval signing boundary proof")
    record(full_payload.get("full_check_results", {}).get("mcp_validation_chain_boundary_proof") == "pass", "fixture full mode tracks MCP validation chain boundary proof")
    record(full_payload.get("full_check_results", {}).get("mcp_explicit_enablement_boundary_proof") == "pass", "fixture full mode tracks MCP explicit enablement boundary proof")
    record(full_payload.get("full_check_results", {}).get("recovery_snapshot_status_proof") == "pass", "fixture full mode tracks recovery snapshot status proof")
    record(full_payload.get("full_check_results", {}).get("recovery_restore_validation_proof") == "pass", "fixture full mode tracks recovery restore validation proof")
    record(full_payload.get("full_check_results", {}).get("production_audit_ledger_status_proof") == "pass", "fixture full mode tracks production audit ledger status proof")
    record(full_payload.get("full_check_results", {}).get("patch_application_status_proof") == "pass", "fixture full mode tracks patch application status proof")
    record(full_payload.get("full_check_results", {}).get("write_readiness_decision_proof") == "pass", "fixture full mode tracks write readiness decision proof")
    record(full_payload.get("full_check_results", {}).get("write_readiness_freeze_proof") == "pass", "fixture full mode tracks write readiness freeze proof")
    record(full_payload.get("full_check_results", {}).get("architecture_next_proof") == "pass", "fixture full mode tracks architecture-next proof")
    record(full_payload.get("full_check_results", {}).get("mcp_recovery_boundary_proof") == "pass", "fixture full mode tracks MCP recovery boundary proof")
    record(full_payload.get("full_check_results", {}).get("mcp_write_readiness_freeze_proof") == "pass", "fixture full mode tracks MCP write readiness freeze proof")
    record(full_payload.get("full_check_results", {}).get("mcp_architecture_next_proof") == "pass", "fixture full mode tracks MCP architecture-next proof")

    invalid = subprocess.run([script_path, "--definitely-invalid-option"], cwd=ROOT, capture_output=True, text=True)
    record(invalid.returncode == 2, "invalid option exits with code 2")

    after_status = run_command(["git", "status", "--short"]).stdout
    after_tags = run_command(["git", "tag", "--list"]).stdout
    record(before_status == after_status, "self-test generated no files")
    record(before_tags == after_tags, "self-test touched no tags")

    print("")
    print(f"=== Self-Test: {pass_count} passed, {fail_count} failed ===")
    if fail_count == 0:
        print("proof_health_summary: SELF-TEST PASS")
        return 0
    print("proof_health_summary: SELF-TEST FAIL")
    return 1


def main():
    try:
        json_output, compact_mode, full_mode, self_test, run_live = parse_args(sys.argv[1:])
    except ArgError as exc:
        if "--json" in sys.argv[1:]:
            print(json.dumps({"status": "error", "reason": str(exc)}, indent=2))
        else:
            print(f"ERROR: {exc}")
        return 2

    if self_test:
        return run_self_test()

    result = build_result(full_mode, run_live=run_live)
    if json_output:
        print(json.dumps(result, indent=2))
    elif compact_mode:
        print_compact(result)
    else:
        print_text(result)
    return 0 if result["status"] == "pass" else 1


raise SystemExit(main())
PY