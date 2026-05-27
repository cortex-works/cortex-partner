use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SigningPolicyStatus {
    ModeledNotConfigured,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SigningPolicyBlocker {
    SigningKeyNotConfigured,
    SignatureVerificationRulesMissing,
    ExplicitEnablementMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SigningPolicyState {
    pub signing_policy_status: SigningPolicyStatus,
    pub signing_available: bool,
    pub signature_required: bool,
    pub key_source_required: bool,
    pub operator_identity_required: bool,
    pub timestamp_required: bool,
    pub proof_binding_required: bool,
    pub production_signature_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    pub private_key_material_configured: bool,
    pub key_files_read: bool,
    pub primary_blocker: SigningPolicyBlocker,
    pub required_blockers: Vec<SigningPolicyBlocker>,
    pub no_signature_created: bool,
    pub no_write_performed: bool,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_signing_policy_state() -> SigningPolicyState {
    SigningPolicyState {
        signing_policy_status: SigningPolicyStatus::ModeledNotConfigured,
        signing_available: false,
        signature_required: true,
        key_source_required: true,
        operator_identity_required: true,
        timestamp_required: true,
        proof_binding_required: true,
        production_signature_available: false,
        key_id: None,
        fingerprint: None,
        signature: None,
        private_key_material_configured: false,
        key_files_read: false,
        primary_blocker: SigningPolicyBlocker::SigningKeyNotConfigured,
        required_blockers: vec![
            SigningPolicyBlocker::SigningKeyNotConfigured,
            SigningPolicyBlocker::SignatureVerificationRulesMissing,
            SigningPolicyBlocker::ExplicitEnablementMissing,
        ],
        no_signature_created: true,
        no_write_performed: true,
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/configuration.md".to_string(),
        ],
        next_human_action: "keep production signing unavailable until key management, signature verification rules, and explicit enablement approval are all available".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{SigningPolicyBlocker, SigningPolicyStatus, build_signing_policy_state};

    #[test]
    fn signing_policy_state_is_not_configured_and_inert() {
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
        assert_eq!(
            state.primary_blocker,
            SigningPolicyBlocker::SigningKeyNotConfigured
        );
        assert!(
            state
                .required_blockers
                .contains(&SigningPolicyBlocker::SignatureVerificationRulesMissing)
        );
        assert!(state.no_signature_created);
        assert!(state.no_write_performed);
    }
}
