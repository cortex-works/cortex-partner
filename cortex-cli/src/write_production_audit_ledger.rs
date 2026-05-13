use anyhow::Result;
use cortex_core::write_production_audit_ledger::{
    ProductionAuditLedgerState, build_production_audit_ledger_state,
};

pub fn run_production_audit_ledger_status(json: bool) -> Result<()> {
    let status = build_production_audit_ledger_state();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_production_audit_ledger_status(&status);
    }

    Ok(())
}

pub fn print_production_audit_ledger_status(status: &ProductionAuditLedgerState) {
    println!("=== Production Audit Ledger Status ===");
    println!(
        "production_audit_ledger_status={:?}",
        status.production_audit_ledger_status
    );
    println!(
        "production_audit_write_available={}",
        status.production_audit_write_available
    );
    println!(
        "required_event_kind_count={}",
        status.required_event_kinds.len()
    );
    println!(
        "tamper_evidence_required={}",
        status.tamper_evidence_required
    );
    println!("append_only_required={}", status.append_only_required);
    println!(
        "external_export_required={}",
        status.external_export_required
    );
    println!("primary_blocker={:?}", status.primary_blocker);
    println!("required_blocker_count={}", status.required_blockers.len());
    println!(
        "no_production_audit_written={}",
        status.no_production_audit_written
    );
    println!(
        "existing_audit_paths_are_non_production={}",
        status.existing_audit_paths_are_non_production
    );
    println!("repo_mutation_detected={}", status.repo_mutation_detected);
    println!("docs_reference_count={}", status.docs_references.len());
    println!("next_human_action={}", status.next_human_action);
}

#[cfg(test)]
mod tests {
    use cortex_core::write_production_audit_ledger::{
        ProductionAuditLedgerStatus, build_production_audit_ledger_state,
    };

    #[test]
    fn production_audit_ledger_status_reports_modeled_not_enabled_state() {
        let state = build_production_audit_ledger_state();

        assert_eq!(
            state.production_audit_ledger_status,
            ProductionAuditLedgerStatus::ModeledNotEnabled
        );
        assert!(!state.production_audit_write_available);
        assert!(state.tamper_evidence_required);
        assert!(state.append_only_required);
        assert!(state.external_export_required);
        assert!(state.no_production_audit_written);
        assert!(state.existing_audit_paths_are_non_production);
        assert!(!state.repo_mutation_detected);
    }
}
