use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::write_preflight::{WritePreflightBlockerCode, WritePreflightDecision};

pub const WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE: &str =
    "I confirm the fixture-only recovery drill preview";
pub const WRITE_CONFIRMATION_PRODUCTION_PHRASE: &str = "I authorize production write execution";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteConfirmationStage {
    ReviewPlan,
    ReviewDiff,
    ReviewApproval,
    ReviewRecovery,
    FinalUserConfirmation,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteConfirmationBlockerCode {
    MissingDecisionId,
    MissingApprovalTokenId,
    MissingAuditSummaryId,
    MissingRecoveryPacketId,
    MissingPhrase,
    WrongPhrase,
    ProductionPhraseRejected,
    PreflightBlocked,
    FixtureDrillUnavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteConfirmationBlocker {
    pub code: WriteConfirmationBlockerCode,
    pub message: String,
}

impl WriteConfirmationBlocker {
    pub fn new(code: WriteConfirmationBlockerCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteConfirmationPhrase {
    pub stage: WriteConfirmationStage,
    pub exact_required: String,
    pub provided: Option<String>,
    pub accepted: bool,
    pub rejected_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteConfirmationRequest {
    pub request_id: String,
    pub preflight_id: String,
    pub plan_id: String,
    pub decision_id: Option<String>,
    pub approval_token_id: Option<String>,
    pub audit_summary_id: Option<String>,
    pub recovery_packet_id: Option<String>,
    pub requested_by: String,
    pub phrase: Option<String>,
}

impl Default for WriteConfirmationRequest {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4().to_string(),
            preflight_id: "unknown-preflight".to_string(),
            plan_id: "unknown-plan".to_string(),
            decision_id: None,
            approval_token_id: None,
            audit_summary_id: None,
            recovery_packet_id: None,
            requested_by: "unknown".to_string(),
            phrase: None,
        }
    }
}

impl WriteConfirmationRequest {
    pub fn from_preflight(
        preflight: &WritePreflightDecision,
        phrase: Option<String>,
        requested_by: impl Into<String>,
    ) -> Self {
        Self {
            preflight_id: preflight.preflight_id.clone(),
            plan_id: preflight.plan_id.clone(),
            decision_id: preflight.decision_id.clone(),
            approval_token_id: preflight.approval_token_id.clone(),
            audit_summary_id: preflight.audit_summary_id.clone(),
            recovery_packet_id: preflight.recovery_packet_id.clone(),
            requested_by: requested_by.into(),
            phrase,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteConfirmationDecision {
    pub confirmation_id: String,
    pub preflight_id: String,
    pub plan_id: String,
    pub decision_id: Option<String>,
    pub approval_token_id: Option<String>,
    pub audit_summary_id: Option<String>,
    pub recovery_packet_id: Option<String>,
    pub stages: Vec<WriteConfirmationStage>,
    pub completed_stages: Vec<WriteConfirmationStage>,
    pub phrase: WriteConfirmationPhrase,
    pub blockers: Vec<WriteConfirmationBlocker>,
    pub fixture_drill_allowed: bool,
    pub production_execution_allowed: bool,
    pub repo_mutation_allowed: bool,
}

pub fn build_write_confirmation_preview(
    preflight: &WritePreflightDecision,
    request: WriteConfirmationRequest,
) -> WriteConfirmationDecision {
    let stages = all_confirmation_stages();
    let phrase = evaluate_phrase(request.phrase.as_deref());
    let mut completed_stages = Vec::new();

    if !request.plan_id.is_empty() {
        completed_stages.push(WriteConfirmationStage::ReviewPlan);
        completed_stages.push(WriteConfirmationStage::ReviewDiff);
    }
    if request.approval_token_id.is_some() {
        completed_stages.push(WriteConfirmationStage::ReviewApproval);
    }
    if request.audit_summary_id.is_some() && request.recovery_packet_id.is_some() {
        completed_stages.push(WriteConfirmationStage::ReviewRecovery);
    }
    if phrase.accepted {
        completed_stages.push(WriteConfirmationStage::FinalUserConfirmation);
    }

    let mut blockers = Vec::new();

    if !preflight.fixture_available {
        blockers.push(WriteConfirmationBlocker::new(
            WriteConfirmationBlockerCode::FixtureDrillUnavailable,
            "write confirmation preview requires fixture drill availability from preflight",
        ));
    }

    if let Some(message) = unexpected_preflight_blockers(preflight) {
        blockers.push(WriteConfirmationBlocker::new(
            WriteConfirmationBlockerCode::PreflightBlocked,
            message,
        ));
    }

    if request.decision_id.is_none() {
        blockers.push(WriteConfirmationBlocker::new(
            WriteConfirmationBlockerCode::MissingDecisionId,
            "write confirmation preview requires a decision id from preflight metadata",
        ));
    }
    if request.approval_token_id.is_none() {
        blockers.push(WriteConfirmationBlocker::new(
            WriteConfirmationBlockerCode::MissingApprovalTokenId,
            "write confirmation preview requires an approval token id",
        ));
    }
    if request.audit_summary_id.is_none() {
        blockers.push(WriteConfirmationBlocker::new(
            WriteConfirmationBlockerCode::MissingAuditSummaryId,
            "write confirmation preview requires an audit summary id",
        ));
    }
    if request.recovery_packet_id.is_none() {
        blockers.push(WriteConfirmationBlocker::new(
            WriteConfirmationBlockerCode::MissingRecoveryPacketId,
            "write confirmation preview requires a recovery packet id",
        ));
    }

    if let Some(blocker) = phrase_blocker(&phrase) {
        blockers.push(blocker);
    }

    dedupe_blockers(&mut blockers);

    let fixture_drill_allowed = blockers.is_empty();

    WriteConfirmationDecision {
        confirmation_id: Uuid::new_v4().to_string(),
        preflight_id: request.preflight_id,
        plan_id: request.plan_id,
        decision_id: request.decision_id,
        approval_token_id: request.approval_token_id,
        audit_summary_id: request.audit_summary_id,
        recovery_packet_id: request.recovery_packet_id,
        stages,
        completed_stages,
        phrase,
        blockers,
        fixture_drill_allowed,
        production_execution_allowed: false,
        repo_mutation_allowed: false,
    }
}

fn all_confirmation_stages() -> Vec<WriteConfirmationStage> {
    vec![
        WriteConfirmationStage::ReviewPlan,
        WriteConfirmationStage::ReviewDiff,
        WriteConfirmationStage::ReviewApproval,
        WriteConfirmationStage::ReviewRecovery,
        WriteConfirmationStage::FinalUserConfirmation,
    ]
}

fn evaluate_phrase(phrase: Option<&str>) -> WriteConfirmationPhrase {
    let provided = phrase.map(|value| value.trim().to_string());
    match provided.as_deref() {
        Some(value) if value == WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE => {
            WriteConfirmationPhrase {
                stage: WriteConfirmationStage::FinalUserConfirmation,
                exact_required: WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE.to_string(),
                provided,
                accepted: true,
                rejected_reason: None,
            }
        }
        Some(value) if value == WRITE_CONFIRMATION_PRODUCTION_PHRASE => WriteConfirmationPhrase {
            stage: WriteConfirmationStage::FinalUserConfirmation,
            exact_required: WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE.to_string(),
            provided,
            accepted: false,
            rejected_reason: Some(
                "production execution remains denied even when an explicit phrase is provided"
                    .to_string(),
            ),
        },
        Some(_) => WriteConfirmationPhrase {
            stage: WriteConfirmationStage::FinalUserConfirmation,
            exact_required: WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE.to_string(),
            provided,
            accepted: false,
            rejected_reason: Some(
                "write confirmation preview requires the exact fixture-only drill phrase"
                    .to_string(),
            ),
        },
        None => WriteConfirmationPhrase {
            stage: WriteConfirmationStage::FinalUserConfirmation,
            exact_required: WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE.to_string(),
            provided: None,
            accepted: false,
            rejected_reason: Some(
                "write confirmation preview requires the exact fixture-only drill phrase"
                    .to_string(),
            ),
        },
    }
}

fn phrase_blocker(phrase: &WriteConfirmationPhrase) -> Option<WriteConfirmationBlocker> {
    match phrase.provided.as_deref() {
        Some(value) if value == WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE => None,
        Some(value) if value == WRITE_CONFIRMATION_PRODUCTION_PHRASE => {
            Some(WriteConfirmationBlocker::new(
                WriteConfirmationBlockerCode::ProductionPhraseRejected,
                phrase
                    .rejected_reason
                    .clone()
                    .unwrap_or_else(|| "production execution remains denied".to_string()),
            ))
        }
        Some(_) => Some(WriteConfirmationBlocker::new(
            WriteConfirmationBlockerCode::WrongPhrase,
            phrase.rejected_reason.clone().unwrap_or_else(|| {
                "write confirmation preview requires the exact fixture-only drill phrase"
                    .to_string()
            }),
        )),
        None => Some(WriteConfirmationBlocker::new(
            WriteConfirmationBlockerCode::MissingPhrase,
            phrase.rejected_reason.clone().unwrap_or_else(|| {
                "write confirmation preview requires the exact fixture-only drill phrase"
                    .to_string()
            }),
        )),
    }
}

fn unexpected_preflight_blockers(preflight: &WritePreflightDecision) -> Option<String> {
    let unexpected = preflight
        .blockers
        .iter()
        .filter(|blocker| {
            !matches!(
                blocker.code,
                WritePreflightBlockerCode::StagedConfirmationRequired
                    | WritePreflightBlockerCode::RollbackDrillRequired
            )
        })
        .map(|blocker| format!("{:?}", blocker.code))
        .collect::<Vec<_>>();

    if unexpected.is_empty() {
        None
    } else {
        Some(format!(
            "write confirmation preview requires preflight to clear all blockers except staged confirmation and rollback drill: {}",
            unexpected.join(", ")
        ))
    }
}

fn dedupe_blockers(blockers: &mut Vec<WriteConfirmationBlocker>) {
    let mut deduped = Vec::with_capacity(blockers.len());
    for blocker in blockers.drain(..) {
        if !deduped
            .iter()
            .any(|existing: &WriteConfirmationBlocker| existing.code == blocker.code)
        {
            deduped.push(blocker);
        }
    }
    *blockers = deduped;
}
