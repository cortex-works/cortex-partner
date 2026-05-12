use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SigningPolicyStatus {
    NotConfigured,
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
    pub production_signature_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    pub private_key_material_configured: bool,
    pub primary_blocker: SigningPolicyBlocker,
    pub required_blockers: Vec<SigningPolicyBlocker>,
    pub no_signature_created: bool,
    pub no_write_performed: bool,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_signing_policy_state() -> SigningPolicyState {
    SigningPolicyState {
        signing_policy_status: SigningPolicyStatus::NotConfigured,
        signing_available: false,
        production_signature_available: false,
        key_id: None,
        fingerprint: None,
        signature: None,
        private_key_material_configured: false,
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
            "docs/beta-batch-j-approval-signing-closure.md".to_string(),
        ],
        next_human_action: "keep production signing unavailable until key management, signature verification rules, and explicit enablement approval are all available".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SigningPolicyBlocker, SigningPolicyStatus, build_signing_policy_state,
    };

    #[test]
    fn signing_policy_state_is_not_configured_and_inert() {
        let state = build_signing_policy_state();

        assert_eq!(state.signing_policy_status, SigningPolicyStatus::NotConfigured);
        assert!(!state.signing_available);
        assert!(!state.production_signature_available);
        assert!(state.key_id.is_none());
        assert!(state.fingerprint.is_none());
        assert!(state.signature.is_none());
        assert!(!state.private_key_material_configured);
        assert_eq!(
            state.primary_blocker,
            SigningPolicyBlocker::SigningKeyNotConfigured
        );
        assert!(state
            .required_blockers
            .contains(&SigningPolicyBlocker::SignatureVerificationRulesMissing));
        assert!(state.no_signature_created);
        assert!(state.no_write_performed);
    }
}