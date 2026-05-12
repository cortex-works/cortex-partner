use chrono::{Duration, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::valve::hash_input;
use crate::write_executor::{
    WriteExecutionDecision, WriteExecutionResult, WriteExecutorMode, WriteExecutorState,
};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteApprovalIssuerMode {
    #[default]
    Disabled,
    FixtureOnly,
    ProductionBlocked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteApprovalScope {
    FixtureOnly,
    Production,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteApprovalDenialReason {
    IssuerDisabled,
    InvalidTtl,
    InvalidScope,
    BlockedDecision,
    FixtureOnlyDecisionRequired,
    ProductionApprovalUnavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteApprovalIssueRequest {
    pub request_id: String,
    pub plan_id: String,
    pub decision_id: Option<String>,
    pub execution_id: Option<String>,
    pub requested_by: String,
    pub scope: WriteApprovalScope,
    pub ttl_seconds: i64,
    pub issuer_mode: WriteApprovalIssuerMode,
    pub repo_root_hash: Option<String>,
    pub repo_context_hash: Option<String>,
}

impl Default for WriteApprovalIssueRequest {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4().to_string(),
            plan_id: "unknown-plan".to_string(),
            decision_id: None,
            execution_id: None,
            requested_by: "unknown".to_string(),
            scope: WriteApprovalScope::FixtureOnly,
            ttl_seconds: 0,
            issuer_mode: WriteApprovalIssuerMode::Disabled,
            repo_root_hash: None,
            repo_context_hash: None,
        }
    }
}

impl WriteApprovalIssueRequest {
    pub fn from_decision(
        decision: &WriteExecutionDecision,
        scope: WriteApprovalScope,
        ttl_seconds: i64,
        issuer_mode: WriteApprovalIssuerMode,
        requested_by: impl Into<String>,
    ) -> Self {
        let requested_by = requested_by.into();
        let repo_context_hash = hash_input(&format!(
            "plan_id={} decision_id={} requested_by={} mode={:?} fixture_execution_enabled={} production_execution_enabled={} repo_mutation_allowed={} blockers={}",
            decision.plan_id,
            decision.execution_id,
            decision.requested_by,
            decision.mode,
            decision.fixture_execution_enabled,
            decision.production_execution_enabled,
            decision.repo_mutation_allowed,
            decision.blockers.len(),
        ));

        Self {
            request_id: Uuid::new_v4().to_string(),
            plan_id: decision.plan_id.clone(),
            decision_id: Some(decision.execution_id.clone()),
            execution_id: None,
            requested_by,
            scope,
            ttl_seconds,
            issuer_mode,
            repo_root_hash: None,
            repo_context_hash: Some(repo_context_hash),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteApprovalToken {
    pub token_id: String,
    pub plan_id: String,
    pub decision_id: Option<String>,
    pub execution_id: Option<String>,
    pub scope: WriteApprovalScope,
    pub issued_at: String,
    pub expires_at: String,
    pub issuer_mode: WriteApprovalIssuerMode,
    pub proof_hash: String,
    pub repo_root_hash: Option<String>,
    pub repo_context_hash: Option<String>,
    pub production_allowed: bool,
    pub fixture_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteApprovalIssueDecision {
    pub request_id: String,
    pub plan_id: String,
    pub decision_id: Option<String>,
    pub execution_id: Option<String>,
    pub scope: WriteApprovalScope,
    pub issuer_mode: WriteApprovalIssuerMode,
    pub issued: bool,
    pub production_allowed: bool,
    pub fixture_only: bool,
    pub denial_reason: Option<WriteApprovalDenialReason>,
    pub blocked_reason: Option<String>,
    pub token: Option<WriteApprovalToken>,
}

impl WriteApprovalIssueDecision {
    pub fn from_request(request: &WriteApprovalIssueRequest) -> Self {
        Self {
            request_id: request.request_id.clone(),
            plan_id: request.plan_id.clone(),
            decision_id: request.decision_id.clone(),
            execution_id: request.execution_id.clone(),
            scope: request.scope,
            issuer_mode: request.issuer_mode,
            issued: false,
            production_allowed: false,
            fixture_only: true,
            denial_reason: None,
            blocked_reason: None,
            token: None,
        }
    }
}

pub fn issue_write_approval_token(
    decision: &WriteExecutionDecision,
    request: WriteApprovalIssueRequest,
) -> WriteApprovalIssueDecision {
    let mut outcome = WriteApprovalIssueDecision::from_request(&request);

    if matches!(request.issuer_mode, WriteApprovalIssuerMode::Disabled) {
        return deny(
            outcome,
            WriteApprovalDenialReason::IssuerDisabled,
            "write approval issuer is disabled by default",
        );
    }

    if request.ttl_seconds <= 0 {
        return deny(
            outcome,
            WriteApprovalDenialReason::InvalidTtl,
            "write approval issuer requires --ttl-seconds greater than zero",
        );
    }

    if matches!(request.scope, WriteApprovalScope::Production) {
        return deny(
            outcome,
            WriteApprovalDenialReason::ProductionApprovalUnavailable,
            "production write approval remains unavailable in this batch",
        );
    }

    if !decision_is_fixture_only_eligible(decision) {
        let denial_reason = if !matches!(decision.mode, WriteExecutorMode::FixtureOnly)
            || !decision.fixture_execution_enabled
            || decision.production_execution_enabled
            || decision.repo_mutation_allowed
        {
            WriteApprovalDenialReason::FixtureOnlyDecisionRequired
        } else {
            WriteApprovalDenialReason::BlockedDecision
        };

        return deny(
            outcome,
            denial_reason,
            "write approval issuer requires a non-blocked fixture-only executor decision",
        );
    }

    let issued_at = Utc::now();
    let expires_at = issued_at + Duration::seconds(request.ttl_seconds);
    let issued_at = issued_at.to_rfc3339();
    let expires_at = expires_at.to_rfc3339();
    let token_id = Uuid::new_v4().to_string();
    let proof_hash = hash_input(&format!(
        "token_id={} plan_id={} decision_id={:?} execution_id={:?} scope={:?} issued_at={} expires_at={} issuer_mode={:?} repo_context_hash={:?}",
        token_id,
        request.plan_id,
        request.decision_id,
        request.execution_id,
        request.scope,
        issued_at,
        expires_at,
        request.issuer_mode,
        request.repo_context_hash,
    ));

    outcome.issued = true;
    outcome.token = Some(WriteApprovalToken {
        token_id,
        plan_id: request.plan_id.clone(),
        decision_id: request.decision_id.clone(),
        execution_id: request.execution_id.clone(),
        scope: request.scope,
        issued_at,
        expires_at,
        issuer_mode: request.issuer_mode,
        proof_hash,
        repo_root_hash: request.repo_root_hash.clone(),
        repo_context_hash: request.repo_context_hash.clone(),
        production_allowed: false,
        fixture_only: true,
    });
    outcome
}

pub fn issue_write_approval_token_for_execution(
    execution: &WriteExecutionResult,
    scope: WriteApprovalScope,
    ttl_seconds: i64,
    issuer_mode: WriteApprovalIssuerMode,
    requested_by: impl Into<String>,
) -> WriteApprovalIssueDecision {
    let repo_context_hash = hash_input(&format!(
        "plan_id={} execution_id={} requested_by={} mode={:?} fixture_execution_enabled={} production_execution_enabled={} repo_mutation_allowed={} state={:?}",
        execution.plan_id,
        execution.execution_id,
        requested_by.into(),
        execution.mode,
        execution.fixture_execution_enabled,
        execution.production_execution_enabled,
        execution.repo_mutation_allowed,
        execution.state,
    ));
    let request = WriteApprovalIssueRequest {
        plan_id: execution.plan_id.clone(),
        decision_id: None,
        execution_id: Some(execution.execution_id.clone()),
        scope,
        ttl_seconds,
        issuer_mode,
        repo_root_hash: None,
        repo_context_hash: Some(repo_context_hash),
        requested_by: execution.execution_id.clone(),
        ..WriteApprovalIssueRequest::default()
    };

    let decision = WriteExecutionDecision {
        execution_id: execution.execution_id.clone(),
        plan_id: execution.plan_id.clone(),
        requested_by: execution.execution_id.clone(),
        mode: execution.mode,
        state: execution.state,
        execution_enabled: execution.execution_enabled,
        production_execution_enabled: execution.production_execution_enabled,
        fixture_execution_enabled: execution.fixture_execution_enabled,
        repo_mutation_allowed: execution.repo_mutation_allowed,
        requires_clean_tree: true,
        requires_approval: true,
        requires_snapshot: true,
        requires_audit: true,
        blockers: execution.blockers.clone(),
        blocked_reason: execution.blocked_reason.clone(),
    };

    issue_write_approval_token(&decision, request)
}

fn decision_is_fixture_only_eligible(decision: &WriteExecutionDecision) -> bool {
    matches!(decision.mode, WriteExecutorMode::FixtureOnly)
        && matches!(decision.state, WriteExecutorState::Planned)
        && decision.fixture_execution_enabled
        && !decision.production_execution_enabled
        && !decision.repo_mutation_allowed
        && decision.blockers.is_empty()
}

fn deny(
    mut decision: WriteApprovalIssueDecision,
    denial_reason: WriteApprovalDenialReason,
    blocked_reason: impl Into<String>,
) -> WriteApprovalIssueDecision {
    decision.denial_reason = Some(denial_reason);
    decision.blocked_reason = Some(blocked_reason.into());
    decision
}
