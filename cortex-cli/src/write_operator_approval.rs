use std::io::Read;

use anyhow::Result;
use cortex_core::{
    write_operator_approval::{OperatorApprovalCeremony, build_operator_approval_ceremony},
    write_repo_executor::RepoExecutorPreflightDecision,
};

pub fn run_operator_approval_ceremony(preflight_json: &str, json: bool) -> Result<()> {
    let preflight_json = read_json_input(preflight_json, "operator approval ceremony")?;
    let preflight: RepoExecutorPreflightDecision = serde_json::from_str(&preflight_json)?;
    let ceremony = build_operator_approval_ceremony(&preflight);

    if json {
        println!("{}", serde_json::to_string_pretty(&ceremony)?);
    } else {
        print_operator_approval_ceremony(&ceremony);
    }

    Ok(())
}

fn read_json_input(input_path: &str, label: &str) -> Result<String> {
    if input_path == "-" {
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty preflight JSON input", label);
        }
        Ok(input)
    } else {
        let input = std::fs::read_to_string(input_path)?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty preflight JSON input", label);
        }
        Ok(input)
    }
}

fn print_operator_approval_ceremony(ceremony: &OperatorApprovalCeremony) {
    println!("=== Operator Approval Ceremony ===");
    println!("ceremony_id={}", ceremony.ceremony_id);
    println!("target_repo_root={}", ceremony.target_repo_root);
    println!("operation_type={:?}", ceremony.operation_type);
    println!("preflight_id={}", ceremony.references.preflight_id);
    println!(
        "plan_id={}",
        ceremony.references.plan_id.as_deref().unwrap_or("none")
    );
    println!(
        "recovery_id={}",
        ceremony.references.recovery_id.as_deref().unwrap_or("none")
    );
    println!(
        "operator_approval_ceremony_status={:?}",
        ceremony.operator_approval_ceremony_status
    );
    println!("signability={:?}", ceremony.signability);
    println!("executability={:?}", ceremony.executability);
    println!("execute_real_status={:?}", ceremony.execute_real_status);
    println!(
        "required_approval_phrase={}",
        ceremony.required_approval_phrase
    );
    println!(
        "required_human_check_count={}",
        ceremony.required_human_checks.len()
    );
    println!(
        "operator_approval_token_issued={}",
        ceremony.operator_approval_token_issued
    );
    println!(
        "production_signature_available={}",
        ceremony.production_signature_available
    );
    println!("execution_enabled={}", ceremony.execution_enabled);
    println!(
        "repo_root_execution_enabled={}",
        ceremony.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        ceremony.repo_root_mutation_allowed
    );
    println!("write_tools_enabled={}", ceremony.write_tools_enabled);
    println!("no_token_issued={}", ceremony.no_token_issued);
    println!("no_signature_created={}", ceremony.no_signature_created);
    println!("no_execution_enabled={}", ceremony.no_execution_enabled);
    println!("no_write_performed={}", ceremony.no_write_performed);
}

#[cfg(test)]
mod tests {
    use cortex_core::{
        write_operator_approval::{
            OperatorApprovalCeremonyStatus, build_operator_approval_ceremony,
        },
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_repo_executor::{RepoExecutorOperation, build_repo_executor_preflight},
    };

    #[test]
    fn operator_approval_ceremony_reports_draft_only_state() {
        let repo_root = tempfile::tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let plan = build_dry_run_write_plan(
            repo_root.path(),
            WritePlanRequest {
                requested_by: "test.operator_approval".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "operator approval ceremony".to_string(),
                proposed_text: Some("hello from ceremony\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        let preflight = build_repo_executor_preflight(
            repo_root.path(),
            &plan,
            RepoExecutorOperation::ReplaceFile,
        );

        let ceremony = build_operator_approval_ceremony(&preflight);

        assert_eq!(
            ceremony.operator_approval_ceremony_status,
            OperatorApprovalCeremonyStatus::DraftOnly
        );
        assert!(!ceremony.operator_approval_token_issued);
        assert!(!ceremony.production_signature_available);
        assert!(!ceremony.execution_enabled);
        assert!(!ceremony.repo_root_execution_enabled);
        assert!(!ceremony.repo_root_mutation_allowed);
        assert!(
            ceremony
                .required_approval_phrase
                .contains(&ceremony.ceremony_id)
        );
    }
}
