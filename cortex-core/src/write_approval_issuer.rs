use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalIssuerStatus {
    DraftOnly,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalIssuerBlocker {
    ProductionIssuerNotEnabled,
    SigningKeyNotConfigured,
    ExplicitEnablementMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ApprovalIssuerState {
    pub approval_issuer_status: ApprovalIssuerStatus,
    pub approval_issuer_available: bool,
    pub production_token_issuance_available: bool,
    pub primary_blocker: ApprovalIssuerBlocker,
    pub required_blockers: Vec<ApprovalIssuerBlocker>,
    pub no_token_issued: bool,
    pub no_signature_created: bool,
    pub no_write_performed: bool,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_approval_issuer_state() -> ApprovalIssuerState {
    ApprovalIssuerState {
        approval_issuer_status: ApprovalIssuerStatus::DraftOnly,
        approval_issuer_available: false,
        production_token_issuance_available: false,
        primary_blocker: ApprovalIssuerBlocker::ProductionIssuerNotEnabled,
        required_blockers: vec![
            ApprovalIssuerBlocker::ProductionIssuerNotEnabled,
            ApprovalIssuerBlocker::SigningKeyNotConfigured,
            ApprovalIssuerBlocker::ExplicitEnablementMissing,
        ],
        no_token_issued: true,
        no_signature_created: true,
        no_write_performed: true,
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/mcp-server-setup.md".to_string(),
        ],
        next_human_action: "keep production approval issuance draft-only until issuer enablement, production signing keys, and explicit enablement approval are all available".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{ApprovalIssuerBlocker, ApprovalIssuerStatus, build_approval_issuer_state};

    #[test]
    fn approval_issuer_state_is_draft_only_and_inert() {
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
        assert!(
            state
                .required_blockers
                .contains(&ApprovalIssuerBlocker::SigningKeyNotConfigured)
        );
        assert!(
            state
                .required_blockers
                .contains(&ApprovalIssuerBlocker::ExplicitEnablementMissing)
        );
        assert!(state.no_token_issued);
        assert!(state.no_signature_created);
        assert!(state.no_write_performed);
        assert!(
            state
                .next_human_action
                .contains("keep production approval issuance draft-only")
        );
    }
}
