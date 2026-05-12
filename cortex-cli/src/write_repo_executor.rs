use anyhow::Result;
use cortex_core::write_repo_executor::{RepoExecutorStatus, build_repo_executor_status};

pub fn run_repo_executor_status(json: bool) -> Result<()> {
    let status = build_repo_executor_status();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_repo_executor_status(&status);
    }

    Ok(())
}

fn print_repo_executor_status(status: &RepoExecutorStatus) {
    println!("=== Repo Executor Status ===");
    println!("design_status={:?}", status.design.design_status);
    println!("mode={:?}", status.design.mode);
    println!("status={:?}", status.design.status);
    println!(
        "repo_root_execution_enabled={}",
        status.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        status.repo_root_mutation_allowed
    );
    println!(
        "requires_clean_tree={}",
        status.preconditions.requires_clean_tree
    );
    println!(
        "requires_preflight={}",
        status.preconditions.requires_preflight
    );
    println!(
        "requires_confirmation={}",
        status.preconditions.requires_confirmation
    );
    println!(
        "requires_approval_token={}",
        status.preconditions.requires_approval_token
    );
    println!(
        "requires_recovery_packet={}",
        status.preconditions.requires_recovery_packet
    );
    println!(
        "requires_audit_ledger={}",
        status.preconditions.requires_audit_ledger
    );
    println!(
        "requires_explicit_product_gate={}",
        status.preconditions.requires_explicit_product_gate
    );
    println!(
        "mcp_executable_tool_allowed={}",
        status.policy.mcp_executable_tool_allowed
    );
    println!("blocker_count={}", status.blockers.len());
    for blocker in &status.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
}

#[cfg(test)]
mod tests {
    use cortex_core::write_repo_executor::{
        RepoExecutorBlockerCode, RepoExecutorDesignStatus, RepoExecutorGateStatus,
        RepoExecutorMode, build_repo_executor_status,
    };

    #[test]
    fn repo_executor_design_reports_disabled_by_default() {
        let status = build_repo_executor_status();

        assert_eq!(status.design.design_status, RepoExecutorDesignStatus::Ready);
        assert_eq!(status.design.mode, RepoExecutorMode::RepoRootDesignGate);
        assert_eq!(status.design.status, RepoExecutorGateStatus::DisabledByDefault);
        assert!(!status.repo_root_execution_enabled);
        assert!(!status.repo_root_mutation_allowed);
        assert!(status.preconditions.requires_clean_tree);
        assert!(status.preconditions.requires_preflight);
        assert!(status.preconditions.requires_confirmation);
        assert!(status.preconditions.requires_approval_token);
        assert!(status.preconditions.requires_recovery_packet);
        assert!(status.preconditions.requires_audit_ledger);
        assert!(status.preconditions.requires_explicit_product_gate);
        assert!(!status.policy.execution_enabled);
        assert!(!status.policy.repo_root_mutation_allowed);
        assert!(!status.policy.mcp_executable_tool_allowed);
        assert!(status
            .blockers
            .iter()
            .any(|blocker| blocker.code == RepoExecutorBlockerCode::RepoRootExecutorDisabled));
    }
}