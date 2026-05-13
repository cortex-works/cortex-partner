use anyhow::Result;
use cortex_core::write_recovery_snapshot::{RecoverySnapshotState, build_recovery_snapshot_state};

pub fn run_recovery_snapshot_status(json: bool) -> Result<()> {
    let status = build_recovery_snapshot_state();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_recovery_snapshot_status(&status);
    }

    Ok(())
}

pub fn print_recovery_snapshot_status(status: &RecoverySnapshotState) {
    println!("=== Recovery Snapshot Status ===");
    println!(
        "recovery_snapshot_status={:?}",
        status.recovery_snapshot_status
    );
    println!(
        "snapshot_capture_available={}",
        status.snapshot_capture_available
    );
    println!("restore_available={}", status.restore_available);
    println!(
        "repo_root_snapshot_allowed={}",
        status.repo_root_snapshot_allowed
    );
    println!(
        "required_snapshot_type_count={}",
        status.required_snapshot_types.len()
    );
    println!("primary_blocker={:?}", status.primary_blocker);
    println!("required_blocker_count={}", status.required_blockers.len());
    println!("no_snapshot_captured={}", status.no_snapshot_captured);
    println!("target_files_copied={}", status.target_files_copied);
    println!("repo_mutation_detected={}", status.repo_mutation_detected);
    println!("no_restore_performed={}", status.no_restore_performed);
    println!("docs_reference_count={}", status.docs_references.len());
    println!("next_human_action={}", status.next_human_action);
}

#[cfg(test)]
mod tests {
    use cortex_core::write_recovery_snapshot::{
        RecoverySnapshotStatus, build_recovery_snapshot_state,
    };

    #[test]
    fn recovery_snapshot_status_reports_modeled_not_enabled_state() {
        let state = build_recovery_snapshot_state();

        assert_eq!(
            state.recovery_snapshot_status,
            RecoverySnapshotStatus::ModeledNotEnabled
        );
        assert!(!state.snapshot_capture_available);
        assert!(!state.restore_available);
        assert!(!state.repo_root_snapshot_allowed);
        assert!(state.no_snapshot_captured);
        assert!(!state.target_files_copied);
        assert!(!state.repo_mutation_detected);
        assert!(state.no_restore_performed);
    }
}
