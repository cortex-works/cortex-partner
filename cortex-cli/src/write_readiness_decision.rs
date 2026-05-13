use std::{path::PathBuf, process::Command};

use anyhow::{Context, Result};
use cortex_core::write_readiness_decision::{
    WriteReadinessDecision, build_write_readiness_decision,
};
use serde_json::{Value, json};

pub fn run_write_readiness_decision(json_output: bool) -> Result<()> {
    let proof_health = load_proof_health_payload();
    let decision = build_write_readiness_decision(&proof_health);

    if json_output {
        println!("{}", serde_json::to_string_pretty(&decision)?);
    } else {
        print_write_readiness_decision(&decision);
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
            "approval_validation_status": "blocked_by_design",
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

fn print_write_readiness_decision(decision: &WriteReadinessDecision) {
    println!("=== Write Readiness Decision ===");
    println!(
        "write_readiness_status={:?}",
        decision.write_readiness_status
    );
    println!("enablement_allowed={}", decision.enablement_allowed);
    println!("execute_real_status={:?}", decision.execute_real_status);
    println!(
        "repo_executor_design_status={:?}",
        decision.repo_executor_design_status
    );
    println!(
        "repo_executor_gate_status={:?}",
        decision.repo_executor_gate_status
    );
    println!(
        "repo_root_execution_enabled={}",
        decision.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        decision.repo_root_mutation_allowed
    );
    println!(
        "approval_issuer_status={:?}",
        decision.approval_issuer_status
    );
    println!("signing_policy_status={:?}", decision.signing_policy_status);
    println!(
        "validation_chain_status={:?}",
        decision.validation_chain_status
    );
    println!(
        "explicit_enablement_status={:?}",
        decision.explicit_enablement_status
    );
    println!("execute_real_allowed={}", decision.execute_real_allowed);
    println!(
        "repo_root_execution_allowed={}",
        decision.repo_root_execution_allowed
    );
    println!(
        "recovery_snapshot_status={:?}",
        decision.recovery_snapshot_status
    );
    println!(
        "production_audit_ledger_status={:?}",
        decision.production_audit_ledger_status
    );
    println!(
        "patch_application_status={:?}",
        decision.patch_application_status
    );
    println!("proof_health_status={}", decision.proof_health_status);
    println!(
        "proof_health_write_tools_enabled={}",
        decision.proof_health_write_tools_enabled
    );
    println!(
        "proof_health_mcp_executable_write_tools={}",
        decision.proof_health_mcp_executable_write_tools
    );
    println!(
        "remaining_blocker_count={}",
        decision.remaining_blockers.len()
    );
    println!(
        "next_required_human_decision={:?}",
        decision.next_required_human_decision
    );
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use cortex_core::write_readiness_decision::{
        WriteReadinessHumanDecision, WriteReadinessStatus, build_write_readiness_decision,
    };
    use cortex_core::{
        write_explicit_enablement::ExplicitEnablementStatus,
        write_validation_chain::ValidationChainStatus,
    };

    #[test]
    fn write_readiness_decision_reports_not_ready_state() {
        let decision = build_write_readiness_decision(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
            "approval_validation_status": "blocked_by_design"
        }));

        assert_eq!(
            decision.write_readiness_status,
            WriteReadinessStatus::NotReady
        );
        assert!(!decision.enablement_allowed);
        assert_eq!(decision.proof_health_status, "pass");
        assert_eq!(
            decision.validation_chain_status,
            ValidationChainStatus::BlockedByDesign
        );
        assert_eq!(
            decision.explicit_enablement_status,
            ExplicitEnablementStatus::Missing
        );
        assert!(!decision.execute_real_allowed);
        assert!(!decision.repo_root_execution_allowed);
        assert_eq!(
            decision.next_required_human_decision,
            WriteReadinessHumanDecision::ApproveNextArchitectureBatchOrStop
        );
    }
}
