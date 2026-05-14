use std::{path::PathBuf, process::Command};

use anyhow::{Context, Result};
use cortex_core::architecture_next::{ArchitectureNextPlan, build_architecture_next_plan};
use serde_json::{Value, json};

pub fn run_architecture_next(json_output: bool) -> Result<()> {
    let proof_health = load_proof_health_payload();
    let plan = build_architecture_next_plan(&proof_health);

    if json_output {
        println!("{}", serde_json::to_string_pretty(&plan)?);
    } else {
        print_architecture_next(&plan);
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

fn print_architecture_next(plan: &ArchitectureNextPlan) {
    println!("=== Architecture Next ===");
    println!(
        "architecture_next_status={:?}",
        plan.architecture_next_status
    );
    println!(
        "continuous_architecture_work_allowed={}",
        plan.continuous_architecture_work_allowed
    );
    println!(
        "irreversible_actions_blocked={}",
        plan.irreversible_actions_blocked
    );
    println!("release_actions_blocked={}", plan.release_actions_blocked);
    println!(
        "live_provider_actions_blocked={}",
        plan.live_provider_actions_blocked
    );
    println!(
        "production_write_actions_blocked={}",
        plan.production_write_actions_blocked
    );
    println!("proof_health_status={}", plan.proof_health_status);
    println!("write_readiness_status={}", plan.write_readiness_status);
    println!(
        "write_readiness_freeze_status={}",
        plan.write_readiness_freeze_status
    );
    println!("remaining_blocker_count={}", plan.remaining_blockers.len());
    println!("next_safe_work_count={}", plan.next_safe_work_items.len());
    println!(
        "blocked_irreversible_work_count={}",
        plan.blocked_irreversible_work_items.len()
    );
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::run_architecture_next;
    use cortex_core::architecture_next::{
        ArchitectureNextStatus, ArchitectureWorkCategory, build_architecture_next_plan,
    };

    #[test]
    fn architecture_next_reports_safe_continuation() {
        let plan = build_architecture_next_plan(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
        }));

        assert_eq!(
            plan.architecture_next_status,
            ArchitectureNextStatus::ReadyForContinuousArchitectureWork
        );
        assert!(plan.continuous_architecture_work_allowed);
        assert!(
            plan.next_safe_work_items
                .iter()
                .any(|item| item.category == ArchitectureWorkCategory::ProofOnly)
        );
        assert!(run_architecture_next(true).is_ok());
    }

    #[test]
    fn architecture_next_lists_blocked_irreversible_work() {
        let plan = build_architecture_next_plan(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
        }));

        assert!(plan.irreversible_actions_blocked);
        assert!(!plan.blocked_irreversible_work_items.is_empty());
        assert!(run_architecture_next(false).is_ok());
    }
}
