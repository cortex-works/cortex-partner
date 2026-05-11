use std::{path::PathBuf, process::Command};

use anyhow::Result;
use cortex_core::write_plan::{
    WritePlan, WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
    build_dry_run_write_plan,
};

pub fn run_write_plan_preview(
    project_root: &str,
    path: &str,
    kind: WritePlanOperationKind,
    summary: &str,
    json: bool,
) -> Result<()> {
    let project_root = PathBuf::from(project_root);
    if !project_root.exists() {
        anyhow::bail!("project root does not exist: {}", project_root.display());
    }
    if !project_root.is_dir() {
        anyhow::bail!("project root is not a directory: {}", project_root.display());
    }

    let dirty_tree_policy_status = detect_dirty_tree_status(&project_root);
    let plan = build_dry_run_write_plan(
        &project_root,
        WritePlanRequest {
            requested_by: "cli.tools.write_plan".to_string(),
            operation_kind: kind,
            target_path_display: path.to_string(),
            summary: summary.to_string(),
            diff_preview_optional: Some(summary.to_string()),
            dirty_tree_policy_status,
        },
    );

    if json {
        println!("{}", serde_json::to_string_pretty(&plan)?);
    } else {
        print_text_dashboard(&plan);
    }
    Ok(())
}

fn detect_dirty_tree_status(project_root: &PathBuf) -> WritePlanDirtyTreePolicyStatus {
    let output = Command::new("git")
        .arg("status")
        .arg("--short")
        .current_dir(project_root)
        .output();

    match output {
        Ok(output) if output.status.success() => {
            if output.stdout.is_empty() {
                WritePlanDirtyTreePolicyStatus::Clean
            } else {
                WritePlanDirtyTreePolicyStatus::Dirty
            }
        }
        _ => WritePlanDirtyTreePolicyStatus::Unknown,
    }
}

fn print_text_dashboard(plan: &WritePlan) {
    let operation = plan.operations.first();
    println!("=== Write Plan Dry Run ===");
    println!("mode=dry_run_only");
    println!("requested_by={}", plan.requested_by);
    println!("execution_enabled={}", plan.execution_enabled);
    println!("write_tools_enabled={}", plan.write_tools_enabled);
    println!("approval_required={:?}", plan.approval_required);
    println!("risk_level={:?}", plan.risk_level);
    println!(
        "path_policy_status={:?}",
        plan.path_policy.status
    );
    if let Some(operation) = operation {
        println!("operation_kind={:?}", operation.operation_kind);
        println!("target_path_display={}", operation.target_path_display);
        println!("target_path={}", operation.target_path);
        println!("summary={}", operation.summary);
    }
    println!(
        "dirty_tree_policy_status={:?}",
        plan.safety_report.dirty_tree_policy_status
    );
    println!(
        "blocked_reason={}",
        plan.blocked_reason
            .as_deref()
            .unwrap_or("none")
    );
    println!("dry_run_only=true");
    println!("rollback_hint={}", plan.safety_report.rollback_hint);
    println!("safety_findings={}", plan.safety_report.safety_findings.len());
    for finding in &plan.safety_report.safety_findings {
        println!("- {}: {}", finding.code, finding.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_plan_preview_preserves_disabled_execution() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "dry-run only".to_string(),
                diff_preview_optional: Some("dry-run only".to_string()),
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        assert!(!plan.execution_enabled);
        assert!(!plan.write_tools_enabled);
    }
}