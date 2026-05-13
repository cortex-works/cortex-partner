use std::{
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result};
use cortex_core::secret_scan::{SecretScanMode, scan_text};
use cortex_core::valve::hash_input;
use cortex_core::write_plan::{
    SandboxApplyResult, SandboxFileResult, SandboxRollbackFileResult, SandboxRollbackPreview,
    SandboxRollbackResult, SandboxWriteSimulation, WriteApprovalPreview, WriteApprovalScope,
    WriteAuditLedgerEventHash, WriteAuditLedgerMode, WriteAuditLedgerPreview, WritePlan,
    WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanPathPolicyStatus,
    WritePlanRequest, WritePlanSecretScanStatus, build_dry_run_write_plan,
    build_write_approval_issue_preview, build_write_approval_preview, evaluate_path_policy,
};

pub struct WritePlanPreviewArgs<'a> {
    pub project_root: &'a str,
    pub path: &'a str,
    pub kind: WritePlanOperationKind,
    pub summary: &'a str,
    pub proposed_text: Option<String>,
    pub proposed_file: Option<String>,
    pub max_preview_lines: usize,
    pub json: bool,
}

pub fn run_write_plan_preview(args: WritePlanPreviewArgs<'_>) -> Result<()> {
    let WritePlanPreviewArgs {
        project_root,
        path,
        kind,
        summary,
        proposed_text,
        proposed_file,
        max_preview_lines,
        json,
    } = args;

    let project_root = PathBuf::from(project_root);
    if max_preview_lines == 0 {
        anyhow::bail!("--max-preview-lines must be greater than zero");
    }
    if !project_root.exists() {
        anyhow::bail!("project root does not exist: {}", project_root.display());
    }
    if !project_root.is_dir() {
        anyhow::bail!(
            "project root is not a directory: {}",
            project_root.display()
        );
    }

    let dirty_tree_policy_status = detect_dirty_tree_status(&project_root);
    let proposed_text = resolve_proposed_text_input(&project_root, proposed_text, proposed_file)?;
    let plan = build_dry_run_write_plan(
        &project_root,
        WritePlanRequest {
            requested_by: "cli.tools.write_plan".to_string(),
            operation_kind: kind,
            target_path_display: path.to_string(),
            summary: summary.to_string(),
            proposed_text,
            max_preview_lines,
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

pub fn run_write_approval_preview(
    plan_json: &str,
    token_plan_id: Option<String>,
    token_scope: Option<WriteApprovalScope>,
    token_expires_at: Option<String>,
    approved_by: Option<String>,
    json: bool,
) -> Result<()> {
    let plan_json = read_plan_json(plan_json)?;
    let plan: WritePlan = serde_json::from_str(&plan_json)
        .context("write approval preview expects valid write plan JSON")?;
    let preview = build_write_approval_preview(
        &plan,
        token_plan_id.as_deref(),
        token_scope,
        token_expires_at.as_deref(),
        approved_by.as_deref(),
    )
    .map_err(anyhow::Error::msg)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&preview)?);
    } else {
        print_approval_preview(&preview);
    }
    Ok(())
}

pub fn run_write_approval_issue_preview(
    plan_json: &str,
    approval_scope: WriteApprovalScope,
    issuer: &str,
    json: bool,
) -> Result<()> {
    let plan_json = read_plan_json(plan_json)?;
    let plan: WritePlan = serde_json::from_str(&plan_json)
        .context("write approval issue preview expects valid write plan JSON")?;
    let preview = build_write_approval_issue_preview(&plan, approval_scope, issuer)
        .map_err(anyhow::Error::msg)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&preview)?);
    } else {
        print_approval_preview(&preview);
    }
    Ok(())
}

pub fn run_write_sandbox_preview(plan_json: &str, json: bool) -> Result<()> {
    let plan_json = read_plan_json(plan_json)?;
    let plan: WritePlan = serde_json::from_str(&plan_json)
        .context("write sandbox preview expects valid write plan JSON")?;
    let simulation = build_write_sandbox_preview(&plan)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&simulation)?);
    } else {
        print_sandbox_preview(&simulation);
    }
    Ok(())
}

pub fn run_write_rollback_preview(sandbox_result_json: &str, json: bool) -> Result<()> {
    let sandbox_result_json = read_plan_json(sandbox_result_json)?;
    let simulation: SandboxWriteSimulation = serde_json::from_str(&sandbox_result_json)
        .context("write rollback preview expects valid sandbox result JSON")?;
    let preview = build_write_rollback_preview(&simulation)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&preview)?);
    } else {
        print_rollback_preview(&preview);
    }
    Ok(())
}

pub fn run_write_audit_ledger_preview(plan_json: &str, json: bool) -> Result<()> {
    let plan_json = read_plan_json(plan_json)?;
    let plan: WritePlan = serde_json::from_str(&plan_json)
        .context("write audit ledger preview expects valid write plan JSON")?;
    let preview = build_write_audit_ledger_preview(&plan);

    if json {
        println!("{}", serde_json::to_string_pretty(&preview)?);
    } else {
        print_audit_ledger_preview(&preview);
    }
    Ok(())
}

fn build_write_sandbox_preview(plan: &WritePlan) -> Result<SandboxWriteSimulation> {
    let operation = plan
        .operations
        .first()
        .ok_or_else(|| anyhow::anyhow!("write sandbox preview requires at least one operation"))?;

    let missing_proposed_text = plan.sandbox_required
        && operation.proposed_text.is_none()
        && !matches!(
            operation.safety_report.secret_scan_status,
            WritePlanSecretScanStatus::BlockedSecretContent
        );

    if missing_proposed_text {
        return Ok(SandboxWriteSimulation {
            plan_id: plan.plan_id.clone(),
            sandbox_root: None,
            temp_dir_only: true,
            sandbox_execution_enabled: false,
            production_execution_enabled: false,
            production_mutated: false,
            apply_result: SandboxApplyResult::BlockedMissingProposedText,
            blocked_reason: Some(
                "sandbox preview requires stored proposed text and the plan did not include it"
                    .to_string(),
            ),
            files: vec![SandboxFileResult {
                operation_kind: operation.operation_kind.clone(),
                target_path: operation.target_path.clone(),
                sandbox_path: None,
                snapshot_path: None,
                target_existed: false,
                applied: false,
                bytes_written: 0,
                applied_content_hash: None,
                original_content_hash: operation.current_content_hash.clone(),
                blocked_reason: Some(
                    "sandbox preview requires stored proposed text and the plan did not include it"
                        .to_string(),
                ),
            }],
        });
    }

    if !plan.sandbox_eligible {
        return Ok(SandboxWriteSimulation {
            plan_id: plan.plan_id.clone(),
            sandbox_root: None,
            temp_dir_only: true,
            sandbox_execution_enabled: false,
            production_execution_enabled: false,
            production_mutated: false,
            apply_result: SandboxApplyResult::BlockedUnsafePlan,
            blocked_reason: Some(plan.sandbox_reason.clone()),
            files: vec![SandboxFileResult {
                operation_kind: operation.operation_kind.clone(),
                target_path: operation.target_path.clone(),
                sandbox_path: None,
                snapshot_path: None,
                target_existed: false,
                applied: false,
                bytes_written: 0,
                applied_content_hash: None,
                original_content_hash: operation.current_content_hash.clone(),
                blocked_reason: Some(plan.sandbox_reason.clone()),
            }],
        });
    }

    let Some(proposed_text) = operation.proposed_text.as_deref() else {
        anyhow::bail!("sandbox preview expected stored proposed text for an eligible plan");
    };

    let sandbox_root = tempfile::Builder::new()
        .prefix("cortex-write-sandbox-")
        .tempdir()
        .context("failed to create temp-dir sandbox root")?
        .keep();
    let sandbox_worktree_root = sandbox_root.join("worktree");
    let sandbox_snapshot_root = sandbox_root.join("snapshots");
    let sandbox_target = sandbox_worktree_root.join(&operation.target_path);
    let sandbox_snapshot = sandbox_snapshot_root.join(&operation.target_path);

    let project_root = PathBuf::from(&plan.path_policy.project_root_display);
    let source_target = project_root.join(&operation.target_path);
    let target_existed = source_target.exists();

    if let Some(parent) = sandbox_target.parent() {
        let parent = parent.to_path_buf();
        std::fs::create_dir_all(&parent).with_context(|| {
            format!(
                "failed to create sandbox worktree parent: {}",
                parent.display()
            )
        })?;
    }

    let snapshot_path = if target_existed {
        let current_text = std::fs::read_to_string(&source_target).with_context(|| {
            format!(
                "sandbox preview requires UTF-8 source text for existing targets: {}",
                source_target.display()
            )
        })?;
        if let Some(parent) = sandbox_snapshot.parent() {
            let parent = parent.to_path_buf();
            std::fs::create_dir_all(&parent).with_context(|| {
                format!(
                    "failed to create sandbox snapshot parent: {}",
                    parent.display()
                )
            })?;
        }
        std::fs::write(&sandbox_snapshot, current_text).with_context(|| {
            format!(
                "failed to write sandbox snapshot for target: {}",
                sandbox_snapshot.display()
            )
        })?;
        Some(sandbox_snapshot.display().to_string())
    } else {
        None
    };

    std::fs::write(&sandbox_target, proposed_text).with_context(|| {
        format!(
            "failed to write proposed text into temp-dir sandbox: {}",
            sandbox_target.display()
        )
    })?;

    Ok(SandboxWriteSimulation {
        plan_id: plan.plan_id.clone(),
        sandbox_root: Some(sandbox_root.display().to_string()),
        temp_dir_only: true,
        sandbox_execution_enabled: false,
        production_execution_enabled: false,
        production_mutated: false,
        apply_result: SandboxApplyResult::AppliedInTempDir,
        blocked_reason: None,
        files: vec![SandboxFileResult {
            operation_kind: operation.operation_kind.clone(),
            target_path: operation.target_path.clone(),
            sandbox_path: Some(sandbox_target.display().to_string()),
            snapshot_path,
            target_existed,
            applied: true,
            bytes_written: proposed_text.len(),
            applied_content_hash: Some(hash_input(proposed_text)),
            original_content_hash: operation.current_content_hash.clone(),
            blocked_reason: None,
        }],
    })
}

fn build_write_rollback_preview(
    simulation: &SandboxWriteSimulation,
) -> Result<SandboxRollbackPreview> {
    let Some(sandbox_root) = simulation.sandbox_root.as_deref() else {
        return Ok(SandboxRollbackPreview {
            plan_id: simulation.plan_id.clone(),
            sandbox_root: None,
            temp_dir_only: true,
            rollback_execution_enabled: false,
            production_execution_enabled: false,
            production_mutated: false,
            rollback_result: SandboxRollbackResult::BlockedUnsafeSandboxResult,
            blocked_reason: Some(
                "rollback preview requires a sandbox result rooted in a temp dir".to_string(),
            ),
            files: simulation
                .files
                .iter()
                .map(|file| SandboxRollbackFileResult {
                    operation_kind: file.operation_kind.clone(),
                    target_path: file.target_path.clone(),
                    sandbox_path: file.sandbox_path.clone(),
                    snapshot_path: file.snapshot_path.clone(),
                    restored: false,
                    deleted: false,
                    content_hash_after: None,
                    blocked_reason: Some(
                        "rollback preview requires a sandbox result rooted in a temp dir"
                            .to_string(),
                    ),
                })
                .collect(),
        });
    };

    let sandbox_root = PathBuf::from(sandbox_root);
    let canonical_sandbox_root = canonical_temp_dir_root(&sandbox_root)?;

    let file = simulation.files.first().ok_or_else(|| {
        anyhow::anyhow!("write rollback preview requires at least one sandbox file")
    })?;

    let sandbox_path = file
        .sandbox_path
        .as_deref()
        .map(PathBuf::from)
        .ok_or_else(|| anyhow::anyhow!("sandbox result did not include a sandbox path"))?;
    validate_sandbox_path(&sandbox_path, &canonical_sandbox_root)?;

    if let Some(snapshot_path) = file.snapshot_path.as_deref() {
        let snapshot_path = PathBuf::from(snapshot_path);
        validate_sandbox_path(&snapshot_path, &canonical_sandbox_root)?;
        let snapshot_contents = std::fs::read_to_string(&snapshot_path).with_context(|| {
            format!(
                "rollback preview requires UTF-8 snapshot text inside the sandbox: {}",
                snapshot_path.display()
            )
        })?;
        std::fs::write(&sandbox_path, &snapshot_contents).with_context(|| {
            format!(
                "failed to restore sandbox file from snapshot: {}",
                sandbox_path.display()
            )
        })?;
        return Ok(SandboxRollbackPreview {
            plan_id: simulation.plan_id.clone(),
            sandbox_root: Some(canonical_sandbox_root.display().to_string()),
            temp_dir_only: true,
            rollback_execution_enabled: false,
            production_execution_enabled: false,
            production_mutated: false,
            rollback_result: SandboxRollbackResult::RestoredSnapshotInTempDir,
            blocked_reason: None,
            files: vec![SandboxRollbackFileResult {
                operation_kind: file.operation_kind.clone(),
                target_path: file.target_path.clone(),
                sandbox_path: Some(sandbox_path.display().to_string()),
                snapshot_path: Some(snapshot_path.display().to_string()),
                restored: true,
                deleted: false,
                content_hash_after: Some(hash_input(&snapshot_contents)),
                blocked_reason: None,
            }],
        });
    }

    if !sandbox_path.exists() {
        return Ok(SandboxRollbackPreview {
            plan_id: simulation.plan_id.clone(),
            sandbox_root: Some(canonical_sandbox_root.display().to_string()),
            temp_dir_only: true,
            rollback_execution_enabled: false,
            production_execution_enabled: false,
            production_mutated: false,
            rollback_result: SandboxRollbackResult::BlockedMissingSnapshot,
            blocked_reason: Some(
                "rollback preview expected a sandbox file or snapshot but neither was available"
                    .to_string(),
            ),
            files: vec![SandboxRollbackFileResult {
                operation_kind: file.operation_kind.clone(),
                target_path: file.target_path.clone(),
                sandbox_path: Some(sandbox_path.display().to_string()),
                snapshot_path: None,
                restored: false,
                deleted: false,
                content_hash_after: None,
                blocked_reason: Some(
                    "rollback preview expected a sandbox file or snapshot but neither was available"
                        .to_string(),
                ),
            }],
        });
    }

    std::fs::remove_file(&sandbox_path).with_context(|| {
        format!(
            "failed to delete sandbox-created file during rollback preview: {}",
            sandbox_path.display()
        )
    })?;

    Ok(SandboxRollbackPreview {
        plan_id: simulation.plan_id.clone(),
        sandbox_root: Some(canonical_sandbox_root.display().to_string()),
        temp_dir_only: true,
        rollback_execution_enabled: false,
        production_execution_enabled: false,
        production_mutated: false,
        rollback_result: SandboxRollbackResult::DeletedCreatedFileInTempDir,
        blocked_reason: None,
        files: vec![SandboxRollbackFileResult {
            operation_kind: file.operation_kind.clone(),
            target_path: file.target_path.clone(),
            sandbox_path: Some(sandbox_path.display().to_string()),
            snapshot_path: None,
            restored: false,
            deleted: true,
            content_hash_after: None,
            blocked_reason: None,
        }],
    })
}

fn build_write_audit_ledger_preview(plan: &WritePlan) -> WriteAuditLedgerPreview {
    let event_hashes = plan
        .audit_summary
        .events
        .iter()
        .map(|event| WriteAuditLedgerEventHash {
            event_id: event.event_id.clone(),
            kind: event.kind.clone(),
            event_hash: hash_input(&format!(
                "{}|{:?}|{}|{:?}|{}",
                event.event_id, event.kind, event.created_at, event.redaction_status, event.detail
            )),
        })
        .collect::<Vec<_>>();
    let ledger_hash = hash_input(&format!(
        "{}|{}|{}",
        plan.plan_id,
        plan.audit_summary.event_count,
        event_hashes
            .iter()
            .map(|entry| entry.event_hash.as_str())
            .collect::<Vec<_>>()
            .join("|")
    ));

    WriteAuditLedgerPreview {
        plan_id: plan.plan_id.clone(),
        event_count: event_hashes.len(),
        event_hashes,
        ledger_hash,
        deterministic_mode: true,
        ledger_mode: WriteAuditLedgerMode::PreviewOnly,
        persistence_enabled: false,
        production_history_mutated: false,
    }
}

fn canonical_temp_dir_root(sandbox_root: &Path) -> Result<PathBuf> {
    let canonical_sandbox_root = std::fs::canonicalize(sandbox_root).with_context(|| {
        format!(
            "sandbox root could not be resolved safely for rollback preview: {}",
            sandbox_root.display()
        )
    })?;
    let canonical_temp_dir = std::fs::canonicalize(std::env::temp_dir())
        .context("system temp dir could not be resolved safely")?;

    if !canonical_sandbox_root.starts_with(&canonical_temp_dir) {
        anyhow::bail!(
            "rollback preview only operates inside temp dirs; sandbox root escapes the system temp directory"
        );
    }

    Ok(canonical_sandbox_root)
}

fn validate_sandbox_path(path: &Path, canonical_sandbox_root: &Path) -> Result<()> {
    let canonical_path = std::fs::canonicalize(path).with_context(|| {
        format!(
            "sandbox rollback path could not be resolved safely: {}",
            path.display()
        )
    })?;

    if !canonical_path.starts_with(canonical_sandbox_root) {
        anyhow::bail!("rollback preview only mutates files inside the recorded temp-dir sandbox");
    }

    Ok(())
}

fn read_plan_json(plan_json: &str) -> Result<String> {
    if plan_json == "-" {
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .context("failed to read write plan JSON from stdin")?;
        if input.trim().is_empty() {
            anyhow::bail!("write approval preview requires non-empty plan JSON input");
        }
        Ok(input)
    } else {
        let input = std::fs::read_to_string(plan_json)
            .with_context(|| format!("failed to read plan JSON from {}", plan_json))?;
        if input.trim().is_empty() {
            anyhow::bail!("write approval preview requires non-empty plan JSON input");
        }
        Ok(input)
    }
}

fn print_approval_preview(preview: &WriteApprovalPreview) {
    println!("=== Write Approval Preview ===");
    println!("plan_id={}", preview.approval_request.plan_id);
    println!(
        "required_scope={:?}",
        preview.approval_request.approval_scope
    );
    println!("request_status={:?}", preview.approval_request.status);
    println!("token_scope={:?}", preview.approval_token.approval_scope);
    println!("token_status={:?}", preview.approval_token.status);
    println!(
        "approved_by={}",
        preview
            .approval_token
            .approved_by
            .as_deref()
            .unwrap_or("none")
    );
    println!(
        "issuer={}",
        preview.approval_token.issuer.as_deref().unwrap_or("none")
    );
    println!(
        "approval_id={}",
        preview
            .approval_token
            .approval_id
            .as_deref()
            .unwrap_or("none")
    );
    println!(
        "issued_at={}",
        preview
            .approval_token
            .issued_at
            .as_deref()
            .unwrap_or("none")
    );
    println!(
        "expires_at={}",
        preview
            .approval_token
            .expires_at
            .as_deref()
            .unwrap_or("none")
    );
    println!(
        "approval_reason={}",
        preview
            .approval_token
            .approval_reason
            .as_deref()
            .unwrap_or("none")
    );
    println!(
        "approval_signature_placeholder={}",
        preview
            .approval_token
            .approval_signature_placeholder
            .as_deref()
            .unwrap_or("none")
    );
    println!(
        "approval_ledger_mode={:?}",
        preview.approval_token.approval_ledger_mode
    );
    println!(
        "production_persistence_enabled={}",
        preview.approval_token.production_persistence_enabled
    );
    println!(
        "execution_enabled={}",
        preview.approval_token.execution_enabled
    );
    println!("audit_event_count={}", preview.audit_summary.event_count);
    println!(
        "blocked_reason={}",
        preview
            .approval_token
            .blocked_reason
            .as_deref()
            .unwrap_or("none")
    );
}

fn print_sandbox_preview(simulation: &SandboxWriteSimulation) {
    println!("=== Write Sandbox Preview ===");
    println!("plan_id={}", simulation.plan_id);
    println!("apply_result={:?}", simulation.apply_result);
    println!("temp_dir_only={}", simulation.temp_dir_only);
    println!(
        "sandbox_root={}",
        simulation.sandbox_root.as_deref().unwrap_or("none")
    );
    println!(
        "blocked_reason={}",
        simulation.blocked_reason.as_deref().unwrap_or("none")
    );
    println!(
        "sandbox_execution_enabled={}",
        simulation.sandbox_execution_enabled
    );
    println!(
        "production_execution_enabled={}",
        simulation.production_execution_enabled
    );
    println!("production_mutated={}", simulation.production_mutated);
    println!("file_count={}", simulation.files.len());
    for file in &simulation.files {
        println!("file_target_path={}", file.target_path);
        println!("file_applied={}", file.applied);
        println!(
            "file_sandbox_path={}",
            file.sandbox_path.as_deref().unwrap_or("none")
        );
        println!(
            "file_snapshot_path={}",
            file.snapshot_path.as_deref().unwrap_or("none")
        );
        println!("file_target_existed={}", file.target_existed);
        println!("file_bytes_written={}", file.bytes_written);
    }
}

fn print_rollback_preview(preview: &SandboxRollbackPreview) {
    println!("=== Write Rollback Preview ===");
    println!("plan_id={}", preview.plan_id);
    println!("rollback_result={:?}", preview.rollback_result);
    println!("temp_dir_only={}", preview.temp_dir_only);
    println!(
        "sandbox_root={}",
        preview.sandbox_root.as_deref().unwrap_or("none")
    );
    println!(
        "blocked_reason={}",
        preview.blocked_reason.as_deref().unwrap_or("none")
    );
    println!(
        "rollback_execution_enabled={}",
        preview.rollback_execution_enabled
    );
    println!(
        "production_execution_enabled={}",
        preview.production_execution_enabled
    );
    println!("production_mutated={}", preview.production_mutated);
    println!("file_count={}", preview.files.len());
    for file in &preview.files {
        println!("file_target_path={}", file.target_path);
        println!("file_restored={}", file.restored);
        println!("file_deleted={}", file.deleted);
        println!(
            "file_sandbox_path={}",
            file.sandbox_path.as_deref().unwrap_or("none")
        );
        println!(
            "file_snapshot_path={}",
            file.snapshot_path.as_deref().unwrap_or("none")
        );
    }
}

fn print_audit_ledger_preview(preview: &WriteAuditLedgerPreview) {
    println!("=== Write Audit Ledger Preview ===");
    println!("plan_id={}", preview.plan_id);
    println!("event_count={}", preview.event_count);
    println!("ledger_hash={}", preview.ledger_hash);
    println!("deterministic_mode={}", preview.deterministic_mode);
    println!("ledger_mode={:?}", preview.ledger_mode);
    println!("persistence_enabled={}", preview.persistence_enabled);
    println!(
        "production_history_mutated={}",
        preview.production_history_mutated
    );
    for entry in &preview.event_hashes {
        println!("event_id={}", entry.event_id);
        println!("event_kind={:?}", entry.kind);
        println!("event_hash={}", entry.event_hash);
    }
}

fn resolve_proposed_text_input(
    project_root: &Path,
    proposed_text: Option<String>,
    proposed_file: Option<String>,
) -> Result<Option<String>> {
    if proposed_text.is_some() && proposed_file.is_some() {
        anyhow::bail!("--proposed-text and --proposed-file cannot be used together");
    }

    if let Some(proposed_text) = proposed_text {
        reject_secret_like_proposed_content(&proposed_text)?;
        return Ok(Some(proposed_text));
    }

    let Some(proposed_file) = proposed_file else {
        return Ok(None);
    };

    let path_policy = evaluate_path_policy(project_root, &proposed_file);
    if !matches!(path_policy.status, WritePlanPathPolicyStatus::Allowed) {
        anyhow::bail!(
            "unsafe proposed file path: {}",
            path_policy
                .blocked_reason
                .as_deref()
                .unwrap_or("proposed file path is blocked")
        );
    }

    let normalized_relative_path = path_policy
        .normalized_relative_path
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("proposed file path did not normalize"))?;
    let full_path = project_root.join(normalized_relative_path);
    if !full_path.exists() {
        anyhow::bail!("proposed file does not exist: {}", proposed_file);
    }
    if !full_path.is_file() {
        anyhow::bail!("proposed file is not a file: {}", proposed_file);
    }

    let content = std::fs::read_to_string(&full_path).with_context(|| {
        format!(
            "proposed file is not valid UTF-8 text: {}",
            full_path.display()
        )
    })?;
    reject_secret_like_proposed_content(&content)?;
    Ok(Some(content))
}

fn reject_secret_like_proposed_content(content: &str) -> Result<()> {
    if scan_text(content, SecretScanMode::Block).raw_secret_present {
        anyhow::bail!("proposed content looks like a secret; refusing to preview it");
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
    println!("sandbox_eligible={}", plan.sandbox_eligible);
    println!("sandbox_reason={}", plan.sandbox_reason);
    println!("sandbox_required={}", plan.sandbox_required);
    println!("sandbox_root_policy={:?}", plan.sandbox_root_policy);
    println!(
        "sandbox_execution_enabled={}",
        plan.sandbox_execution_enabled
    );
    println!(
        "production_execution_enabled={}",
        plan.production_execution_enabled
    );
    println!("approval_required={:?}", plan.approval_required);
    println!("approval_scope={:?}", plan.approval_request.approval_scope);
    println!("approval_status={:?}", plan.approval_request.status);
    println!("risk_level={:?}", plan.risk_level);
    println!("audit_event_count={}", plan.audit_summary.event_count);
    println!(
        "audit_redaction_status={:?}",
        plan.audit_summary.redaction_status
    );
    println!(
        "audit_persistence_enabled={}",
        plan.audit_summary.persistence_enabled
    );
    println!("path_policy_status={:?}", plan.path_policy.status);
    if let Some(operation) = operation {
        println!("operation_kind={:?}", operation.operation_kind);
        println!("target_path_display={}", operation.target_path_display);
        println!("target_path={}", operation.target_path);
        println!("summary={}", operation.summary);
        println!("preview_mode={:?}", operation.preview_mode);
        println!("content_kind={:?}", operation.content_kind);
        println!(
            "current_content_hash={}",
            operation.current_content_hash.as_deref().unwrap_or("none")
        );
        println!(
            "proposed_content_hash={}",
            operation.proposed_content_hash.as_deref().unwrap_or("none")
        );
        println!(
            "diff_preview_truncated={}",
            operation.diff_preview_truncated
        );
        println!(
            "diff_preview_line_count={}",
            operation.diff_preview_line_count
        );
        println!(
            "diff_preview_max_lines={}",
            operation.diff_preview_max_lines
        );
        println!(
            "diff_preview={}",
            operation.diff_preview.as_deref().unwrap_or("unavailable")
        );
    }
    println!(
        "dirty_tree_policy_status={:?}",
        plan.safety_report.dirty_tree_policy_status
    );
    println!("rollback_strategy={:?}", plan.rollback_manifest.strategy);
    println!(
        "rollback_safety_status={:?}",
        plan.rollback_manifest.safety_status
    );
    println!(
        "rollback_available={}",
        plan.rollback_manifest.rollback_available
    );
    println!(
        "rollback_requires_snapshot={}",
        plan.rollback_manifest.rollback_requires_snapshot
    );
    println!(
        "rollback_execution_enabled={}",
        plan.rollback_manifest.rollback_execution_enabled
    );
    if let Some(rollback_entry) = plan.rollback_manifest.entries.first() {
        println!("rollback_target_path={}", rollback_entry.target_path);
        println!(
            "rollback_original_hash={}",
            rollback_entry.original_hash.as_deref().unwrap_or("none")
        );
        println!(
            "rollback_proposed_hash={}",
            rollback_entry.proposed_hash.as_deref().unwrap_or("none")
        );
        println!(
            "rollback_instruction={}",
            rollback_entry.rollback_instruction
        );
    }
    println!(
        "blocked_reason={}",
        plan.blocked_reason.as_deref().unwrap_or("none")
    );
    println!("dry_run_only=true");
    println!("rollback_hint={}", plan.safety_report.rollback_hint);
    println!(
        "safety_findings={}",
        plan.safety_report.safety_findings.len()
    );
    for finding in &plan.safety_report.safety_findings {
        println!("- {}: {}", finding.code, finding.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_core::{
        valve::hash_input,
        write_plan::{
            WriteApprovalLedgerMode, WriteApprovalScope, WriteApprovalStatus, WriteAuditLedgerMode,
            WritePlanAuditKind, WritePlanParentPolicyStatus, WritePlanSandboxRootPolicy,
            WritePlanSymlinkBoundaryStatus,
        },
    };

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
                proposed_text: Some("updated content".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        assert!(!plan.execution_enabled);
        assert!(!plan.write_tools_enabled);
    }

    #[test]
    fn write_plan_sandbox_marks_safe_text_plan_eligible() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "old line\n").unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        assert!(plan.sandbox_eligible);
        assert!(plan.sandbox_required);
        assert_eq!(
            plan.sandbox_root_policy,
            WritePlanSandboxRootPolicy::TempDirProjectMirrorOnly
        );
        assert!(!plan.sandbox_execution_enabled);
        assert!(!plan.production_execution_enabled);
    }

    #[test]
    fn write_plan_sandbox_marks_blocked_path_ineligible() {
        let temp = tempfile::tempdir().unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: ".env".to_string(),
                summary: "blocked env write".to_string(),
                proposed_text: None,
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        assert!(!plan.sandbox_eligible);
        assert!(!plan.sandbox_required);
        assert_eq!(
            plan.sandbox_root_policy,
            WritePlanSandboxRootPolicy::BlockedUnsafePath
        );
        assert!(
            plan.sandbox_reason
                .to_ascii_lowercase()
                .contains("sensitive")
        );
        assert!(!plan.sandbox_execution_enabled);
        assert!(!plan.production_execution_enabled);
    }

    #[test]
    fn write_plan_sandbox_requires_safe_path_even_without_preview() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "old line\n").unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "missing preview".to_string(),
                proposed_text: None,
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        assert!(!plan.sandbox_eligible);
        assert!(plan.sandbox_required);
        assert_eq!(
            plan.sandbox_root_policy,
            WritePlanSandboxRootPolicy::TempDirProjectMirrorOnly
        );
        assert!(plan.sandbox_reason.contains("safe text preview"));
        assert!(!plan.sandbox_execution_enabled);
        assert!(!plan.production_execution_enabled);
    }

    #[test]
    fn write_sandbox_preview_applies_in_temp_dir_without_repo_mutation() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "old line\n").unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let simulation = build_write_sandbox_preview(&plan).unwrap();

        assert_eq!(
            simulation.apply_result,
            SandboxApplyResult::AppliedInTempDir
        );
        assert!(simulation.temp_dir_only);
        assert!(!simulation.sandbox_execution_enabled);
        assert!(!simulation.production_execution_enabled);
        assert!(!simulation.production_mutated);

        let file = &simulation.files[0];
        let sandbox_path = file.sandbox_path.as_ref().unwrap();
        let sandbox_contents = std::fs::read_to_string(sandbox_path).unwrap();
        assert_eq!(sandbox_contents, "new line\n");
        assert_eq!(
            std::fs::read_to_string(temp.path().join("README.md")).unwrap(),
            "old line\n"
        );
        assert!(file.snapshot_path.is_some());
    }

    #[test]
    fn write_sandbox_preview_blocks_unsafe_plan() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: ".env".to_string(),
                summary: "blocked env write".to_string(),
                proposed_text: None,
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let simulation = build_write_sandbox_preview(&plan).unwrap();

        assert_eq!(
            simulation.apply_result,
            SandboxApplyResult::BlockedUnsafePlan
        );
        assert!(simulation.sandbox_root.is_none());
        assert!(!simulation.production_mutated);
        assert!(
            simulation
                .blocked_reason
                .as_deref()
                .unwrap_or("")
                .contains("sensitive")
        );
    }

    #[test]
    fn write_sandbox_preview_blocks_missing_proposed_text() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "old line\n").unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "missing preview".to_string(),
                proposed_text: None,
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let simulation = build_write_sandbox_preview(&plan).unwrap();

        assert_eq!(
            simulation.apply_result,
            SandboxApplyResult::BlockedMissingProposedText
        );
        assert!(simulation.sandbox_root.is_none());
        assert!(!simulation.production_mutated);
        assert!(
            simulation
                .blocked_reason
                .as_deref()
                .unwrap_or("")
                .contains("stored proposed text")
        );
    }

    #[test]
    fn write_rollback_preview_restores_snapshot_in_temp_dir() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "old line\n").unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let simulation = build_write_sandbox_preview(&plan).unwrap();
        let rollback = build_write_rollback_preview(&simulation).unwrap();

        assert_eq!(
            rollback.rollback_result,
            SandboxRollbackResult::RestoredSnapshotInTempDir
        );
        let sandbox_path = rollback.files[0].sandbox_path.as_deref().unwrap();
        assert_eq!(std::fs::read_to_string(sandbox_path).unwrap(), "old line\n");
        assert!(rollback.files[0].restored);
        assert!(!rollback.production_mutated);
    }

    #[test]
    fn write_rollback_preview_deletes_created_temp_file() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("docs")).unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Create,
                target_path_display: "docs/todo.txt".to_string(),
                summary: "create todo".to_string(),
                proposed_text: Some("todo item\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let simulation = build_write_sandbox_preview(&plan).unwrap();
        let sandbox_path = simulation.files[0]
            .sandbox_path
            .as_deref()
            .unwrap()
            .to_string();
        assert!(Path::new(&sandbox_path).exists());

        let rollback = build_write_rollback_preview(&simulation).unwrap();

        assert_eq!(
            rollback.rollback_result,
            SandboxRollbackResult::DeletedCreatedFileInTempDir
        );
        assert!(!Path::new(&sandbox_path).exists());
        assert!(rollback.files[0].deleted);
        assert!(!rollback.production_mutated);
    }

    #[test]
    fn write_rollback_preview_rejects_non_temp_sandbox_root() {
        let current_dir = std::env::current_dir().unwrap();
        let simulation = SandboxWriteSimulation {
            plan_id: "plan-1".to_string(),
            sandbox_root: Some(current_dir.display().to_string()),
            temp_dir_only: true,
            sandbox_execution_enabled: false,
            production_execution_enabled: false,
            production_mutated: false,
            apply_result: SandboxApplyResult::AppliedInTempDir,
            blocked_reason: None,
            files: vec![SandboxFileResult {
                operation_kind: WritePlanOperationKind::Replace,
                target_path: "README.md".to_string(),
                sandbox_path: Some(current_dir.join("README.md").display().to_string()),
                snapshot_path: Some(current_dir.join("README.md").display().to_string()),
                target_existed: true,
                applied: true,
                bytes_written: 0,
                applied_content_hash: None,
                original_content_hash: None,
                blocked_reason: None,
            }],
        };

        let error = build_write_rollback_preview(&simulation).unwrap_err();

        assert!(error.to_string().contains("only operates inside temp dirs"));
    }

    #[test]
    fn write_plan_existing_file_produces_diff_preview() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "old line\n").unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let operation = &plan.operations[0];
        assert_eq!(
            operation.preview_mode,
            cortex_core::write_plan::WritePlanPreviewMode::ReplacePreview
        );
        assert_eq!(
            operation.content_kind,
            cortex_core::write_plan::WritePlanContentKind::Text
        );
        assert_eq!(
            operation.current_content_hash,
            Some(hash_input("old line\n"))
        );
        assert_eq!(
            operation.proposed_content_hash,
            Some(hash_input("new line\n"))
        );
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("--- a/README.md")
        );
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("+++ b/README.md")
        );
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("-old line")
        );
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("+new line")
        );
    }

    #[test]
    fn write_plan_new_file_produces_create_preview() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("notes")).unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Create,
                target_path_display: "notes/todo.txt".to_string(),
                summary: "create todo file".to_string(),
                proposed_text: Some("first\nsecond\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let operation = &plan.operations[0];
        assert_eq!(
            operation.preview_mode,
            cortex_core::write_plan::WritePlanPreviewMode::CreatePreview
        );
        assert_eq!(operation.current_content_hash, None);
        assert_eq!(
            operation.proposed_content_hash,
            Some(hash_input("first\nsecond\n"))
        );
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("--- /dev/null")
        );
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("+++ b/notes/todo.txt")
        );
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("+first")
        );
    }

    #[test]
    fn write_plan_unsafe_path_produces_no_diff_preview() {
        let temp = tempfile::tempdir().unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "../secret.txt".to_string(),
                summary: "unsafe preview".to_string(),
                proposed_text: Some("blocked".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let operation = &plan.operations[0];
        assert_eq!(operation.diff_preview, None);
        assert_eq!(
            operation.preview_mode,
            cortex_core::write_plan::WritePlanPreviewMode::BlockedUnsafePath
        );
        assert_eq!(operation.diff_preview_line_count, 0);
    }

    #[test]
    fn write_plan_large_preview_is_truncated() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "one\ntwo\nthree\nfour\n").unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "truncate diff".to_string(),
                proposed_text: Some("ONE\nTWO\nTHREE\nFOUR\nFIVE\n".to_string()),
                max_preview_lines: 4,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let operation = &plan.operations[0];
        assert!(operation.diff_preview_truncated);
        assert_eq!(operation.diff_preview_line_count, 4);
        assert_eq!(operation.diff_preview_max_lines, 4);
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("truncated to 4 lines")
        );
    }

    #[test]
    fn write_plan_hashes_are_stable() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "same content\n").unwrap();

        let build = || {
            build_dry_run_write_plan(
                temp.path(),
                WritePlanRequest {
                    requested_by: "cli.tools.write_plan".to_string(),
                    operation_kind: WritePlanOperationKind::Replace,
                    target_path_display: "README.md".to_string(),
                    summary: "stable hash".to_string(),
                    proposed_text: Some("next content\n".to_string()),
                    max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                    dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
                },
            )
        };

        let first = build();
        let second = build();
        assert_eq!(
            first.operations[0].current_content_hash,
            second.operations[0].current_content_hash
        );
        assert_eq!(
            first.operations[0].proposed_content_hash,
            second.operations[0].proposed_content_hash
        );
    }

    #[test]
    fn write_plan_proposed_file_reads_safe_text() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("draft.txt"), "preview me\n").unwrap();

        let content =
            resolve_proposed_text_input(temp.path(), None, Some("draft.txt".to_string())).unwrap();

        assert_eq!(content, Some("preview me\n".to_string()));
    }

    #[test]
    fn write_plan_proposed_file_rejects_unsafe_path() {
        let temp = tempfile::tempdir().unwrap();
        let error =
            resolve_proposed_text_input(temp.path(), None, Some("../secret.txt".to_string()))
                .unwrap_err();

        assert!(error.to_string().contains("unsafe proposed file path"));
    }

    #[cfg(unix)]
    #[test]
    fn write_plan_path_policy_blocks_existing_symlink_escape() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_file = outside.path().join("secret.txt");
        std::fs::write(&outside_file, "secret\n").unwrap();
        symlink(&outside_file, temp.path().join("escape-link")).unwrap();

        let policy = evaluate_path_policy(temp.path(), "escape-link");

        assert_eq!(
            policy.status,
            WritePlanPathPolicyStatus::BlockedOutsideProjectRoot
        );
        assert!(policy.target_exists);
        assert!(!policy.safe_parent_exists);
        assert_eq!(
            policy.parent_policy_status,
            WritePlanParentPolicyStatus::EscapesProjectRoot
        );
        assert_eq!(
            policy.symlink_boundary_status,
            WritePlanSymlinkBoundaryStatus::EscapesProjectRoot
        );
    }

    #[cfg(unix)]
    #[test]
    fn write_plan_path_policy_blocks_missing_target_under_symlinked_parent() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_dir = outside.path().join("outside-dir");
        std::fs::create_dir_all(&outside_dir).unwrap();
        symlink(&outside_dir, temp.path().join("escape-dir")).unwrap();

        let policy = evaluate_path_policy(temp.path(), "escape-dir/new.txt");

        assert_eq!(
            policy.status,
            WritePlanPathPolicyStatus::BlockedOutsideProjectRoot
        );
        assert!(!policy.target_exists);
        assert!(!policy.safe_parent_exists);
        assert_eq!(
            policy.parent_policy_status,
            WritePlanParentPolicyStatus::EscapesProjectRoot
        );
        assert_eq!(
            policy.symlink_boundary_status,
            WritePlanSymlinkBoundaryStatus::EscapesProjectRoot
        );
    }

    #[test]
    fn write_plan_path_policy_allows_missing_target_with_safe_parent() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("notes")).unwrap();

        let policy = evaluate_path_policy(temp.path(), "notes/todo.txt");

        assert_eq!(policy.status, WritePlanPathPolicyStatus::Allowed);
        assert!(!policy.target_exists);
        assert!(policy.safe_parent_exists);
        assert_eq!(
            policy.parent_policy_status,
            WritePlanParentPolicyStatus::SafeExistingParent
        );
        assert_eq!(
            policy.symlink_boundary_status,
            WritePlanSymlinkBoundaryStatus::InsideProjectRoot
        );
    }

    #[test]
    fn write_plan_path_policy_blocks_missing_parent_separately() {
        let temp = tempfile::tempdir().unwrap();

        let policy = evaluate_path_policy(temp.path(), "missing/todo.txt");

        assert_eq!(
            policy.status,
            WritePlanPathPolicyStatus::BlockedMissingParent
        );
        assert!(!policy.target_exists);
        assert!(!policy.safe_parent_exists);
        assert_eq!(
            policy.parent_policy_status,
            WritePlanParentPolicyStatus::MissingParent
        );
        assert_eq!(
            policy.symlink_boundary_status,
            WritePlanSymlinkBoundaryStatus::NotChecked
        );
    }

    #[test]
    fn write_plan_rejects_conflicting_proposed_inputs() {
        let temp = tempfile::tempdir().unwrap();
        let error = resolve_proposed_text_input(
            temp.path(),
            Some("from text".to_string()),
            Some("draft.txt".to_string()),
        )
        .unwrap_err();

        assert!(
            error
                .to_string()
                .contains("--proposed-text and --proposed-file cannot be used together")
        );
    }

    #[test]
    fn write_plan_rejects_secret_like_proposed_text() {
        let temp = tempfile::tempdir().unwrap();
        let error = resolve_proposed_text_input(
            temp.path(),
            Some("OPENAI_API_KEY=sk-test-secret".to_string()),
            None,
        )
        .unwrap_err();

        assert!(
            error
                .to_string()
                .contains("proposed content looks like a secret")
        );
    }

    #[test]
    fn write_plan_secret_scan_blocks_raw_sk_token() {
        let temp = tempfile::tempdir().unwrap();
        let error = resolve_proposed_text_input(
            temp.path(),
            Some("note sk-1234567890abcdefghijklmnop".to_string()),
            None,
        )
        .unwrap_err();

        assert!(
            error
                .to_string()
                .contains("proposed content looks like a secret")
        );
    }

    #[test]
    fn write_plan_secret_scan_blocks_raw_ai_za_token() {
        let temp = tempfile::tempdir().unwrap();
        let error = resolve_proposed_text_input(
            temp.path(),
            Some("AIza1234567890abcdefghijklmnop".to_string()),
            None,
        )
        .unwrap_err();

        assert!(
            error
                .to_string()
                .contains("proposed content looks like a secret")
        );
    }

    #[test]
    fn write_plan_secret_scan_redacts_existing_file_preview() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(
            temp.path().join("README.md"),
            "OPENAI_API_KEY=sk-1234567890abcdefghijklmnop\n",
        )
        .unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("safe replacement\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let operation = &plan.operations[0];
        assert_eq!(
            plan.safety_report.secret_scan_status,
            cortex_core::write_plan::WritePlanSecretScanStatus::RedactedSecretContent
        );
        assert!(
            operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("[REDACTED_SECRET]")
        );
        assert!(
            !operation
                .diff_preview
                .as_deref()
                .unwrap_or("")
                .contains("sk-1234567890abcdefghijklmnop")
        );
    }

    #[test]
    fn rollback_manifest_for_new_file_is_future_delete_only() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("notes")).unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Create,
                target_path_display: "notes/todo.txt".to_string(),
                summary: "create todo file".to_string(),
                proposed_text: Some("first\nsecond\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let manifest = &plan.rollback_manifest;
        let entry = &manifest.entries[0];
        assert_eq!(
            manifest.strategy,
            cortex_core::write_plan::RollbackStrategy::DeleteCreatedFileFutureOnly
        );
        assert_eq!(
            manifest.safety_status,
            cortex_core::write_plan::RollbackSafetyStatus::FutureDeleteOnly
        );
        assert!(!manifest.rollback_available);
        assert!(!manifest.rollback_requires_snapshot);
        assert!(!manifest.rollback_execution_enabled);
        assert_eq!(entry.target_path, "notes/todo.txt");
        assert_eq!(entry.original_hash, None);
        assert_eq!(entry.proposed_hash, Some(hash_input("first\nsecond\n")));
        assert!(
            entry
                .rollback_instruction
                .contains("delete the created file")
        );
    }

    #[test]
    fn rollback_manifest_for_existing_text_requires_snapshot() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("README.md"), "old line\n").unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let manifest = &plan.rollback_manifest;
        let entry = &manifest.entries[0];
        assert_eq!(
            manifest.strategy,
            cortex_core::write_plan::RollbackStrategy::RestoreSnapshotFutureOnly
        );
        assert_eq!(
            manifest.safety_status,
            cortex_core::write_plan::RollbackSafetyStatus::RequiresSnapshot
        );
        assert!(!manifest.rollback_available);
        assert!(manifest.rollback_requires_snapshot);
        assert_eq!(entry.original_hash, Some(hash_input("old line\n")));
        assert_eq!(entry.proposed_hash, Some(hash_input("new line\n")));
        assert!(
            entry
                .rollback_instruction
                .contains("capture a pre-write snapshot")
        );
    }

    #[test]
    fn rollback_manifest_for_unsafe_path_is_blocked() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "../secret.txt".to_string(),
                summary: "unsafe preview".to_string(),
                proposed_text: Some("blocked".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let manifest = &plan.rollback_manifest;
        let entry = &manifest.entries[0];
        assert_eq!(
            manifest.strategy,
            cortex_core::write_plan::RollbackStrategy::Unavailable
        );
        assert_eq!(
            manifest.safety_status,
            cortex_core::write_plan::RollbackSafetyStatus::BlockedUnsafePath
        );
        assert!(!manifest.rollback_available);
        assert!(!manifest.rollback_requires_snapshot);
        assert!(manifest.blocked_reason.is_some());
        assert_eq!(entry.target_path, "../secret.txt");
    }

    #[test]
    fn rollback_manifest_missing_original_hash_stays_unavailable() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("opaque.bin"), [0xff, 0x00, 0xfe]).unwrap();

        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "opaque.bin".to_string(),
                summary: "binary target".to_string(),
                proposed_text: Some("replacement text".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let manifest = &plan.rollback_manifest;
        let entry = &manifest.entries[0];
        assert_eq!(
            manifest.strategy,
            cortex_core::write_plan::RollbackStrategy::Unavailable
        );
        assert_eq!(
            manifest.safety_status,
            cortex_core::write_plan::RollbackSafetyStatus::MissingOriginalHash
        );
        assert!(!manifest.rollback_available);
        assert!(!manifest.rollback_requires_snapshot);
        assert_eq!(entry.original_hash, None);
        assert!(
            entry
                .rollback_instruction
                .contains("no original content hash")
        );
    }

    #[test]
    fn write_approval_blocks_missing_token() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preview = build_write_approval_preview(&plan, None, None, None, None).unwrap();
        assert_eq!(
            preview.approval_request.approval_scope,
            WriteApprovalScope::DryRunPlan
        );
        assert_eq!(
            preview.approval_token.status,
            WriteApprovalStatus::BlockedMissingApproval
        );
        assert!(!preview.approval_token.execution_enabled);
    }

    #[test]
    fn write_approval_blocks_expired_token() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preview = build_write_approval_preview(
            &plan,
            Some(plan.plan_id.as_str()),
            Some(WriteApprovalScope::DryRunPlan),
            Some("2000-01-01T00:00:00Z"),
            Some("reviewer"),
        )
        .unwrap();

        assert_eq!(
            preview.approval_token.status,
            WriteApprovalStatus::BlockedExpiredApproval
        );
    }

    #[test]
    fn write_approval_blocks_plan_mismatch() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preview = build_write_approval_preview(
            &plan,
            Some("different-plan-id"),
            Some(WriteApprovalScope::DryRunPlan),
            Some("2999-01-01T00:00:00Z"),
            Some("reviewer"),
        )
        .unwrap();

        assert_eq!(
            preview.approval_token.status,
            WriteApprovalStatus::BlockedPlanMismatch
        );
    }

    #[test]
    fn write_approval_requires_multi_file_scope() {
        let temp = tempfile::tempdir().unwrap();
        let mut plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        let mut second_operation = plan.operations[0].clone();
        second_operation.target_path = "docs/second.md".to_string();
        second_operation.target_path_display = "docs/second.md".to_string();
        plan.operations.push(second_operation);

        let preview = build_write_approval_preview(
            &plan,
            Some(plan.plan_id.as_str()),
            Some(WriteApprovalScope::SingleFile),
            Some("2999-01-01T00:00:00Z"),
            Some("reviewer"),
        )
        .unwrap();

        assert_eq!(
            preview.approval_request.approval_scope,
            WriteApprovalScope::MultiFile
        );
        assert_eq!(
            preview.approval_token.status,
            WriteApprovalStatus::BlockedInsufficientScope
        );
    }

    #[test]
    fn write_approval_preview_stays_non_executable_when_scope_matches() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preview = build_write_approval_preview(
            &plan,
            Some(plan.plan_id.as_str()),
            Some(WriteApprovalScope::DryRunPlan),
            Some("2999-01-01T00:00:00Z"),
            Some("reviewer"),
        )
        .unwrap();

        assert_eq!(
            preview.approval_token.status,
            WriteApprovalStatus::PreviewOnlySatisfied
        );
        assert!(!preview.approval_token.execution_enabled);
    }

    #[test]
    fn write_approval_issue_preview_populates_issuer_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preview =
            build_write_approval_issue_preview(&plan, WriteApprovalScope::DryRunPlan, "reviewer")
                .unwrap();

        assert_eq!(
            preview.approval_token.status,
            WriteApprovalStatus::PreviewOnlySatisfied
        );
        assert!(preview.approval_token.approval_id.is_some());
        assert!(preview.approval_token.issued_at.is_some());
        assert_eq!(preview.approval_token.issuer.as_deref(), Some("reviewer"));
        assert_eq!(
            preview.approval_token.approval_ledger_mode,
            WriteApprovalLedgerMode::PreviewOnly
        );
        assert!(!preview.approval_token.production_persistence_enabled);
        assert!(
            preview
                .approval_token
                .approval_signature_placeholder
                .as_deref()
                .unwrap_or("")
                .contains("preview-only-signature")
        );
    }

    #[test]
    fn write_approval_issue_preview_blocks_insufficient_scope() {
        let temp = tempfile::tempdir().unwrap();
        let mut plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "replace README".to_string(),
                proposed_text: Some("new line\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        let mut second_operation = plan.operations[0].clone();
        second_operation.target_path = "docs/second.md".to_string();
        second_operation.target_path_display = "docs/second.md".to_string();
        plan.operations.push(second_operation);

        let preview =
            build_write_approval_issue_preview(&plan, WriteApprovalScope::SingleFile, "reviewer")
                .unwrap();

        assert_eq!(
            preview.approval_request.approval_scope,
            WriteApprovalScope::MultiFile
        );
        assert_eq!(
            preview.approval_token.status,
            WriteApprovalStatus::BlockedInsufficientScope
        );
        assert_eq!(preview.approval_token.issuer.as_deref(), Some("reviewer"));
        assert!(!preview.approval_token.production_persistence_enabled);
    }

    #[test]
    fn write_plan_audit_summary_tracks_expected_events() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "audit README".to_string(),
                proposed_text: Some("AUDIT_MARKER_123\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let kinds = plan
            .audit_summary
            .events
            .iter()
            .map(|event| event.kind.clone())
            .collect::<Vec<_>>();

        assert!(kinds.contains(&WritePlanAuditKind::PlanCreated));
        assert!(kinds.contains(&WritePlanAuditKind::DiffPreviewGenerated));
        assert!(kinds.contains(&WritePlanAuditKind::ApprovalRequired));
        assert!(kinds.contains(&WritePlanAuditKind::RollbackManifestCreated));
        assert!(kinds.contains(&WritePlanAuditKind::ExecutionBlocked));
        assert_eq!(
            plan.audit_summary.event_count,
            plan.audit_summary.events.len()
        );
        assert!(!plan.audit_summary.persistence_enabled);
        assert!(!plan.audit_summary.production_history_mutated);
        assert!(!plan.audit_summary.raw_secret_present);
    }

    #[test]
    fn write_plan_audit_summary_redacts_raw_content() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "audit README".to_string(),
                proposed_text: Some("AUDIT_MARKER_123\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let audit_json = serde_json::to_string(&plan.audit_summary).unwrap();
        assert!(!audit_json.contains("AUDIT_MARKER_123"));
    }

    #[test]
    fn write_audit_ledger_preview_is_deterministic() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "audit ledger".to_string(),
                proposed_text: Some("AUDIT_LEDGER_MARKER\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let first = build_write_audit_ledger_preview(&plan);
        let second = build_write_audit_ledger_preview(&plan);

        assert_eq!(first, second);
        assert!(first.deterministic_mode);
        assert_eq!(first.ledger_mode, WriteAuditLedgerMode::PreviewOnly);
        assert!(!first.persistence_enabled);
        assert!(!first.production_history_mutated);
    }

    #[test]
    fn write_audit_ledger_preview_includes_event_hashes() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "audit ledger".to_string(),
                proposed_text: Some("AUDIT_LEDGER_MARKER\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preview = build_write_audit_ledger_preview(&plan);

        assert_eq!(preview.event_count, plan.audit_summary.events.len());
        assert_eq!(preview.event_hashes.len(), plan.audit_summary.events.len());
        assert!(
            preview
                .event_hashes
                .iter()
                .all(|entry| !entry.event_hash.is_empty())
        );
        assert!(!preview.ledger_hash.is_empty());
    }

    #[test]
    fn write_plan_audit_summary_flags_unsafe_path_blocking() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "../secret.txt".to_string(),
                summary: "unsafe preview".to_string(),
                proposed_text: Some("blocked".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let kinds = plan
            .audit_summary
            .events
            .iter()
            .map(|event| event.kind.clone())
            .collect::<Vec<_>>();
        assert!(kinds.contains(&WritePlanAuditKind::UnsafePathBlocked));
    }

    #[test]
    fn write_approval_audit_summary_marks_preview_only() {
        let temp = tempfile::tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            temp.path(),
            WritePlanRequest {
                requested_by: "cli.tools.write_plan".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "audit README".to_string(),
                proposed_text: Some("AUDIT_MARKER_123\n".to_string()),
                max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preview = build_write_approval_preview(
            &plan,
            Some(plan.plan_id.as_str()),
            Some(WriteApprovalScope::DryRunPlan),
            Some("2999-01-01T00:00:00Z"),
            Some("reviewer"),
        )
        .unwrap();

        let kinds = preview
            .audit_summary
            .events
            .iter()
            .map(|event| event.kind.clone())
            .collect::<Vec<_>>();
        assert!(kinds.contains(&WritePlanAuditKind::ApprovalPreviewed));
        assert!(kinds.contains(&WritePlanAuditKind::ExecutionBlocked));
        assert!(!preview.audit_summary.persistence_enabled);
        assert!(!preview.audit_summary.production_history_mutated);
        assert!(!preview.audit_summary.raw_secret_present);
    }
}
