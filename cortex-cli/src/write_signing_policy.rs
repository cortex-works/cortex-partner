use anyhow::Result;
use cortex_core::write_signing_policy::{SigningPolicyState, build_signing_policy_state};

pub fn run_signing_policy_status(json: bool) -> Result<()> {
    let status = build_signing_policy_state();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_signing_policy_status(&status);
    }

    Ok(())
}

pub fn print_signing_policy_status(status: &SigningPolicyState) {
    println!("=== Signing Policy Status ===");
    println!("signing_policy_status={:?}", status.signing_policy_status);
    println!("signing_available={}", status.signing_available);
    println!("signature_required={}", status.signature_required);
    println!("key_source_required={}", status.key_source_required);
    println!(
        "operator_identity_required={}",
        status.operator_identity_required
    );
    println!("timestamp_required={}", status.timestamp_required);
    println!("proof_binding_required={}", status.proof_binding_required);
    println!(
        "production_signature_available={}",
        status.production_signature_available
    );
    println!("key_id={}", status.key_id.as_deref().unwrap_or("none"));
    println!(
        "fingerprint={}",
        status.fingerprint.as_deref().unwrap_or("none")
    );
    println!(
        "signature={}",
        status.signature.as_deref().unwrap_or("none")
    );
    println!(
        "private_key_material_configured={}",
        status.private_key_material_configured
    );
    println!("key_files_read={}", status.key_files_read);
    println!("primary_blocker={:?}", status.primary_blocker);
    println!("required_blocker_count={}", status.required_blockers.len());
    println!("no_signature_created={}", status.no_signature_created);
    println!("no_write_performed={}", status.no_write_performed);
    println!("docs_reference_count={}", status.docs_references.len());
    println!("next_human_action={}", status.next_human_action);
}

#[cfg(test)]
mod tests {
    use cortex_core::write_signing_policy::{SigningPolicyStatus, build_signing_policy_state};

    #[test]
    fn signing_policy_status_reports_not_configured_state() {
        let state = build_signing_policy_state();

        assert_eq!(
            state.signing_policy_status,
            SigningPolicyStatus::ModeledNotConfigured
        );
        assert!(!state.signing_available);
        assert!(state.signature_required);
        assert!(state.key_source_required);
        assert!(state.operator_identity_required);
        assert!(state.timestamp_required);
        assert!(state.proof_binding_required);
        assert!(!state.production_signature_available);
        assert!(state.key_id.is_none());
        assert!(state.fingerprint.is_none());
        assert!(state.signature.is_none());
        assert!(!state.private_key_material_configured);
        assert!(!state.key_files_read);
        assert!(state.no_signature_created);
        assert!(state.no_write_performed);
    }
}
