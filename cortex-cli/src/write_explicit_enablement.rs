use anyhow::Result;
use cortex_core::write_explicit_enablement::{
    ExplicitEnablementState, build_explicit_enablement_state,
};

pub fn run_explicit_enablement_status(json: bool) -> Result<()> {
    let status = build_explicit_enablement_state();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_explicit_enablement_status(&status);
    }

    Ok(())
}

pub fn print_explicit_enablement_status(status: &ExplicitEnablementState) {
    println!("=== Explicit Enablement Status ===");
    println!(
        "explicit_enablement_status={:?}",
        status.explicit_enablement_status
    );
    println!("enablement_allowed={}", status.enablement_allowed);
    println!("execute_real_allowed={}", status.execute_real_allowed);
    println!(
        "repo_root_execution_allowed={}",
        status.repo_root_execution_allowed
    );
    println!("execute_real_status={:?}", status.execute_real_status);
    println!(
        "repo_executor_design_status={:?}",
        status.repo_executor_design_status
    );
    println!(
        "repo_executor_gate_status={:?}",
        status.repo_executor_gate_status
    );
    println!("approval_issuer_status={:?}", status.approval_issuer_status);
    println!("signing_policy_status={:?}", status.signing_policy_status);
    println!(
        "validation_chain_status={:?}",
        status.validation_chain_status
    );
    println!(
        "recovery_snapshot_status={:?}",
        status.recovery_snapshot_status
    );
    println!(
        "production_audit_ledger_status={:?}",
        status.production_audit_ledger_status
    );
    println!(
        "patch_application_status={:?}",
        status.patch_application_status
    );
    println!(
        "required_prerequisite_count={}",
        status.required_prerequisites.len()
    );
    println!("primary_blocker={:?}", status.primary_blocker);
    println!("required_blocker_count={}", status.required_blockers.len());
    println!("docs_reference_count={}", status.docs_references.len());
    println!("next_human_action={}", status.next_human_action);
}

#[cfg(test)]
mod tests {
    use cortex_core::write_explicit_enablement::{
        ExplicitEnablementStatus, build_explicit_enablement_state,
    };

    #[test]
    fn explicit_enablement_status_reports_missing_state() {
        let state = build_explicit_enablement_state();

        assert_eq!(
            state.explicit_enablement_status,
            ExplicitEnablementStatus::Missing
        );
        assert!(!state.enablement_allowed);
        assert!(!state.execute_real_allowed);
        assert!(!state.repo_root_execution_allowed);
    }
}
