use anyhow::Result;
use cortex_core::write_approval_issuer::{ApprovalIssuerState, build_approval_issuer_state};

pub fn run_approval_issuer_status(json: bool) -> Result<()> {
    let status = build_approval_issuer_state();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_approval_issuer_status(&status);
    }

    Ok(())
}

pub fn print_approval_issuer_status(status: &ApprovalIssuerState) {
    println!("=== Approval Issuer Status ===");
    println!("approval_issuer_status={:?}", status.approval_issuer_status);
    println!(
        "approval_issuer_available={}",
        status.approval_issuer_available
    );
    println!(
        "production_token_issuance_available={}",
        status.production_token_issuance_available
    );
    println!("primary_blocker={:?}", status.primary_blocker);
    println!("required_blocker_count={}", status.required_blockers.len());
    println!("no_token_issued={}", status.no_token_issued);
    println!("no_signature_created={}", status.no_signature_created);
    println!("no_write_performed={}", status.no_write_performed);
    println!("docs_reference_count={}", status.docs_references.len());
    println!("next_human_action={}", status.next_human_action);
}

#[cfg(test)]
mod tests {
    use cortex_core::write_approval_issuer::{
        ApprovalIssuerBlocker, ApprovalIssuerStatus, build_approval_issuer_state,
    };

    #[test]
    fn approval_issuer_status_reports_draft_only_state() {
        let state = build_approval_issuer_state();

        assert_eq!(
            state.approval_issuer_status,
            ApprovalIssuerStatus::DraftOnly
        );
        assert!(!state.approval_issuer_available);
        assert!(!state.production_token_issuance_available);
        assert_eq!(
            state.primary_blocker,
            ApprovalIssuerBlocker::ProductionIssuerNotEnabled
        );
        assert!(state.no_token_issued);
        assert!(state.no_signature_created);
        assert!(state.no_write_performed);
    }
}
