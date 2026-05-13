use anyhow::Result;
use cortex_core::write_validation_chain::{ValidationChainState, build_validation_chain_state};

pub fn run_validation_chain_status(json: bool) -> Result<()> {
    let status = build_validation_chain_state();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_validation_chain_status(&status);
    }

    Ok(())
}

pub fn print_validation_chain_status(status: &ValidationChainState) {
    println!("=== Validation Chain Status ===");
    println!(
        "validation_chain_status={:?}",
        status.validation_chain_status
    );
    println!("validation_passed={}", status.validation_passed);
    println!("required_check_count={}", status.required_checks.len());
    println!("primary_blocker={:?}", status.primary_blocker);
    println!("required_blocker_count={}", status.required_blockers.len());
    println!("repo_mutation_detected={}", status.repo_mutation_detected);
    println!("no_write_performed={}", status.no_write_performed);
    println!("docs_reference_count={}", status.docs_references.len());
    println!("next_human_action={}", status.next_human_action);
}

#[cfg(test)]
mod tests {
    use cortex_core::write_validation_chain::{
        ValidationChainStatus, build_validation_chain_state,
    };

    #[test]
    fn validation_chain_status_reports_blocked_design_state() {
        let state = build_validation_chain_state();

        assert_eq!(
            state.validation_chain_status,
            ValidationChainStatus::BlockedByDesign
        );
        assert!(!state.validation_passed);
        assert!(!state.repo_mutation_detected);
        assert!(state.no_write_performed);
    }
}
