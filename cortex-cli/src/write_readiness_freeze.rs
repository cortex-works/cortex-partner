use std::{path::PathBuf, process::Command};

use anyhow::{Context, Result};
use cortex_core::write_readiness_freeze::{WriteReadinessFreeze, build_write_readiness_freeze};
use serde_json::{Value, json};

pub fn run_write_readiness_freeze(json_output: bool) -> Result<()> {
    let proof_health = load_proof_health_payload();
    let freeze = build_write_readiness_freeze(&proof_health);

    if json_output {
        println!("{}", serde_json::to_string_pretty(&freeze)?);
    } else {
        print_write_readiness_freeze(&freeze);
    }

    Ok(())
}

fn load_proof_health_payload() -> Value {
    match try_load_proof_health_payload() {
        Ok(payload) => payload,
        Err(error) => json!({
            "status": "missing",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
            "error": error.to_string(),
        }),
    }
}

fn try_load_proof_health_payload() -> Result<Value> {
    let script_path = resolve_proof_health_script()
        .context("unable to locate scripts/proof-health-summary.sh")?;
    let output = Command::new(&script_path)
        .arg("--json")
        .output()
        .with_context(|| format!("failed to run {}", script_path.display()))?;
    let stdout =
        String::from_utf8(output.stdout).context("proof health summary emitted non-utf8 output")?;
    match serde_json::from_str(&stdout) {
        Ok(payload) => Ok(payload),
        Err(parse_error) => {
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                anyhow::bail!(
                    "{} exited with status {}: {}",
                    script_path.display(),
                    output.status,
                    stderr.trim()
                );
            }

            Err(parse_error).context("proof health summary did not emit valid JSON")
        }
    }
}

fn resolve_proof_health_script() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(current_dir) = std::env::current_dir() {
        candidates.push(current_dir.join("scripts/proof-health-summary.sh"));
    }
    if let Some(repo_root) = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent() {
        candidates.push(repo_root.join("scripts/proof-health-summary.sh"));
    }

    candidates.into_iter().find(|path| path.is_file())
}

fn print_write_readiness_freeze(freeze: &WriteReadinessFreeze) {
    println!("=== Write Readiness Freeze ===");
    println!("write_readiness_status={:?}", freeze.write_readiness_status);
    println!("enablement_allowed={}", freeze.enablement_allowed);
    println!("execute_real_disabled={}", freeze.execute_real_disabled);
    println!(
        "repo_root_execution_disabled={}",
        freeze.repo_root_execution_disabled
    );
    println!(
        "approval_issuer_draft_only={}",
        freeze.approval_issuer_draft_only
    );
    println!(
        "signing_policy_not_configured={}",
        freeze.signing_policy_not_configured
    );
    println!(
        "validation_chain_blocked_by_design={}",
        freeze.validation_chain_blocked_by_design
    );
    println!(
        "recovery_snapshot_not_enabled={}",
        freeze.recovery_snapshot_not_enabled
    );
    println!(
        "production_audit_ledger_not_enabled={}",
        freeze.production_audit_ledger_not_enabled
    );
    println!(
        "patch_application_design_only={}",
        freeze.patch_application_design_only
    );
    println!(
        "explicit_enablement_missing={}",
        freeze.explicit_enablement_missing
    );
    println!(
        "final_write_decision_required={}",
        freeze.final_write_decision_required
    );
    println!(
        "future_enablement_requires_new_approval={}",
        freeze.future_enablement_requires_new_approval
    );
    println!("proof_health_status={}", freeze.proof_health_status);
    println!("blocker_count={}", freeze.blockers.len());
    println!(
        "recommended_next_decision={:?}",
        freeze.recommended_next_decision
    );
    for option in &freeze.human_decision_options {
        println!(
            "human_decision={} requires_new_approval={} summary={}",
            option.label, option.requires_new_approval, option.summary
        );
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::run_write_readiness_freeze;
    use cortex_core::write_readiness_freeze::{
        WriteReadinessFreezeHumanDecision, WriteReadinessFreezeRecommendation,
        build_write_readiness_freeze,
    };

    #[test]
    fn write_readiness_freeze_reports_not_ready_state() {
        let freeze = build_write_readiness_freeze(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
        }));

        assert!(freeze.execute_real_disabled);
        assert!(freeze.repo_root_execution_disabled);
        assert!(!freeze.enablement_allowed);
        assert!(freeze.final_write_decision_required);
        assert_eq!(
            freeze.recommended_next_decision,
            WriteReadinessFreezeRecommendation::StopOrAuthorizeFutureEnablementDesign
        );

        assert!(run_write_readiness_freeze(true).is_ok());
    }

    #[test]
    fn write_readiness_freeze_lists_stop_and_future_design_options() {
        let freeze = build_write_readiness_freeze(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
        }));

        assert_eq!(freeze.human_decision_options.len(), 2);
        assert_eq!(
            freeze.human_decision_options[0].decision,
            WriteReadinessFreezeHumanDecision::Stop
        );
        assert_eq!(
            freeze.human_decision_options[1].decision,
            WriteReadinessFreezeHumanDecision::ProceedToFutureEnablementDesign
        );
        assert!(freeze.human_decision_options[1].requires_new_approval);

        assert!(run_write_readiness_freeze(false).is_ok());
    }
}
