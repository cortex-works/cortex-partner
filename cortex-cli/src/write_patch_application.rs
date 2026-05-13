use anyhow::Result;
use cortex_core::write_patch_application::{PatchApplicationState, build_patch_application_state};

pub fn run_patch_application_status(json: bool) -> Result<()> {
    let status = build_patch_application_state();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_patch_application_status(&status);
    }

    Ok(())
}

pub fn print_patch_application_status(status: &PatchApplicationState) {
    println!("=== Patch Application Status ===");
    println!(
        "patch_application_status={:?}",
        status.patch_application_status
    );
    println!("apply_available={}", status.apply_available);
    println!("no_patch_applied={}", status.no_patch_applied);
    println!(
        "supported_patch_format_count={}",
        status.supported_patch_formats.len()
    );
    println!("required_check_count={}", status.required_checks.len());
    println!("primary_blocker={:?}", status.primary_blocker);
    println!("required_blocker_count={}", status.required_blockers.len());
    println!("repo_mutation_detected={}", status.repo_mutation_detected);
    println!("docs_reference_count={}", status.docs_references.len());
    println!("next_human_action={}", status.next_human_action);
}

#[cfg(test)]
mod tests {
    use cortex_core::write_patch_application::{
        PatchApplicationStatus, build_patch_application_state,
    };

    #[test]
    fn patch_application_status_reports_design_only_state() {
        let state = build_patch_application_state();

        assert_eq!(
            state.patch_application_status,
            PatchApplicationStatus::DesignOnly
        );
        assert!(!state.apply_available);
        assert!(state.no_patch_applied);
        assert!(!state.repo_mutation_detected);
    }
}
