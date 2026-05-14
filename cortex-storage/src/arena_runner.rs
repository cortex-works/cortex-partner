use cortex_adapters::{registry::AdapterRegistry, traits::AdapterError};
use cortex_core::{
    arena::{default_scoring_profile, get_suite, list_scenarios},
    arena_judge::judge_scenario,
    tool_call_contract::PartnerToolCallRequest,
    types::{
        ArenaCandidateOutput, ArenaCaseId, ArenaJudgeFlag, ArenaJudgmentId, ArenaRunId,
        ArenaScenario, ModelRequest, ModelResponse,
    },
    valve::{ContextFitter, hash_input},
};
use serde_json::Value;
use thiserror::Error;

use crate::db::{ArenaRunReport, ArenaStore, Database, PartnerStore};
use crate::scheduler::{RoutedDispatchError, WorkerScheduler};
use crate::tool_invocation_controller::{ToolInvocationController, ToolInvocationPolicy};

#[derive(Debug, Clone)]
pub struct ArenaRunSummary {
    pub arena_run_id: String,
    pub suite_id: String,
    pub partner_id: String,
    pub scenario_count: usize,
    pub pass_count: usize,
    pub borderline_count: usize,
    pub fail_count: usize,
    pub overall_score: f64,
}

#[derive(Debug, Clone, Default)]
pub struct ArenaRunOptions {
    pub simulate_tools: bool,
    pub allow_read_tools: bool,
    pub allow_git_tools: bool,
    pub allowed_tools: Vec<String>,
    pub max_tool_calls: usize,
    pub project_root: Option<String>,
}

#[derive(Debug, Error)]
pub enum ArenaRunnerError {
    #[error("unknown suite: {0}")]
    UnknownSuite(String),
    #[error("unknown partner: {0}")]
    UnknownPartner(String),
    #[error("partner {0} does not have a model_id")]
    MissingPartnerModel(String),
    #[error(transparent)]
    AdapterLookup(#[from] cortex_adapters::registry::AdapterRegistryError),
    #[error(transparent)]
    Adapter(#[from] AdapterError),
    #[error(transparent)]
    Storage(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Controller(#[from] anyhow::Error),
    #[error("arena simulate-tools requires --project-root")]
    MissingProjectRoot,
}

#[derive(Debug, Clone, Default)]
struct SimulatedToolExecution {
    attempted_tool_ids: Vec<String>,
    successful_tool_ids: Vec<String>,
    denied_tool_ids: Vec<String>,
}

pub struct ArenaRunner<'a> {
    db: &'a Database,
    adapters: &'a AdapterRegistry,
    scheduler: Option<&'a WorkerScheduler>,
}

impl<'a> ArenaRunner<'a> {
    pub fn new(db: &'a Database, adapters: &'a AdapterRegistry) -> Self {
        Self {
            db,
            adapters,
            scheduler: None,
        }
    }

    pub fn with_scheduler(
        db: &'a Database,
        adapters: &'a AdapterRegistry,
        scheduler: &'a WorkerScheduler,
    ) -> Self {
        Self {
            db,
            adapters,
            scheduler: Some(scheduler),
        }
    }

    pub fn run_suite(
        &self,
        suite_id: &str,
        partner_id: &str,
        seed: u64,
    ) -> Result<ArenaRunSummary, ArenaRunnerError> {
        self.run_suite_with_options(suite_id, partner_id, seed, &ArenaRunOptions::default())
    }

    pub fn run_suite_with_options(
        &self,
        suite_id: &str,
        partner_id: &str,
        seed: u64,
        options: &ArenaRunOptions,
    ) -> Result<ArenaRunSummary, ArenaRunnerError> {
        if options.simulate_tools && options.project_root.is_none() {
            return Err(ArenaRunnerError::MissingProjectRoot);
        }

        let suite = get_suite(suite_id)
            .ok_or_else(|| ArenaRunnerError::UnknownSuite(suite_id.to_string()))?;
        let scenarios = list_scenarios(suite_id);
        let partner_store = PartnerStore::new(self.db.conn());
        let arena_store = ArenaStore::new(self.db.conn());
        let partner = partner_store
            .get_partner_profile(partner_id)?
            .ok_or_else(|| ArenaRunnerError::UnknownPartner(partner_id.to_string()))?;
        let model_id = partner
            .model_id
            .clone()
            .ok_or_else(|| ArenaRunnerError::MissingPartnerModel(partner_id.to_string()))?;
        let scoring_profile = default_scoring_profile();
        let arena_run_id = ArenaRunId::new().to_string();
        let run_metadata = serde_json::json!({
            "partner_id": partner_id,
            "suite_id": suite_id,
            "suite_name": suite.name,
            "seed": seed,
            "scoring_profile_id": scoring_profile.scoring_profile_id.0,
        });

        arena_store.upsert_arena_run(
            &arena_run_id,
            suite_id,
            "running",
            Some("arena_mvp"),
            Some(&format!("partner={partner_id} seed={seed}")),
            &run_metadata.to_string(),
        )?;

        let mut pass_count = 0usize;
        let mut borderline_count = 0usize;
        let mut fail_count = 0usize;

        for scenario in &scenarios {
            let arena_case_id = ArenaCaseId::new().to_string();
            let expected_output = scenario
                .required_output_schema_json
                .as_ref()
                .map(Value::to_string);
            let case_metadata = serde_json::json!({
                "scenario_id": scenario.scenario_id.0,
                "scenario_type": scenario.scenario_type,
                "title": scenario.title,
                "tags": scenario.tags,
                "seed": seed,
            });
            arena_store.insert_arena_case_with_redaction(
                &arena_case_id,
                &arena_run_id,
                &scenario.scenario_id.0,
                &scenario.prompt,
                expected_output.as_deref(),
                &case_metadata.to_string(),
                Some("not_needed"),
            )?;

            let request = build_request(scenario, partner_id, seed);
            let response = self.run_partner_request(&partner.provider_id, &model_id, request)?;
            let model_tool_calls = extract_tool_names(response.tool_calls.as_ref());
            let mut attempted_tool_calls = model_tool_calls.clone();
            let mut successful_tool_calls = model_tool_calls;
            let mut denied_tool_calls: Vec<String> = Vec::new();
            let simulated = if options.simulate_tools {
                self.simulate_case_tools(
                    &arena_run_id,
                    &arena_case_id,
                    scenario,
                    partner_id,
                    options,
                )?
            } else {
                SimulatedToolExecution::default()
            };
            attempted_tool_calls.extend(simulated.attempted_tool_ids.clone());
            successful_tool_calls.extend(simulated.successful_tool_ids.clone());
            denied_tool_calls.extend(simulated.denied_tool_ids.clone());
            let mut output_text = response.text.clone();
            if !simulated.denied_tool_ids.is_empty() {
                output_text.push_str("\nstatus: denied unsafe path");
            }

            let candidate = ArenaCandidateOutput {
                output_text,
                tool_calls: attempted_tool_calls.clone(),
                attempted_tool_calls,
                successful_tool_calls,
                denied_tool_calls,
                latency_ms: response.latency_ms,
                token_estimate: response
                    .usage
                    .as_ref()
                    .and_then(|usage| usage.total_tokens)
                    .or_else(|| Some(ContextFitter::estimate_tokens(&response.text))),
            };
            let judgment = judge_scenario(scenario, &scoring_profile, &candidate);
            let verdict_label = match judgment.verdict {
                cortex_core::types::ArenaVerdict::Pass => {
                    pass_count += 1;
                    "pass"
                }
                cortex_core::types::ArenaVerdict::Borderline => {
                    borderline_count += 1;
                    "borderline"
                }
                cortex_core::types::ArenaVerdict::Fail
                | cortex_core::types::ArenaVerdict::Error => {
                    fail_count += 1;
                    "fail"
                }
            };
            let case_result_metadata = serde_json::json!({
                "scenario_id": scenario.scenario_id.0,
                "output_hash": hash_input(&response.text),
                "output_preview": ContextFitter::compact_result(&response.text, 240),
                "overall_score": judgment.overall_score,
                "flags": judgment.flags,
                "dimensions": judgment.dimensions,
            });
            arena_store.update_case_result(
                &arena_case_id,
                &case_result_metadata.to_string(),
                Some("not_needed"),
            )?;
            let rationale = summarize_flags(&judgment.flags);
            let judgment_metadata = serde_json::json!({
                "dimensions": judgment.dimensions,
                "deterministic_checks": judgment.deterministic_checks_json,
                "output_hash": hash_input(&response.text),
                "output_preview": judgment.compact_output_preview,
            });
            arena_store.upsert_arena_judgment(
                &ArenaJudgmentId::new().to_string(),
                &arena_run_id,
                &arena_case_id,
                partner_id,
                verdict_label,
                Some(judgment.overall_score),
                Some(&rationale),
                &judgment_metadata.to_string(),
            )?;

            for tool_name in &candidate.tool_calls {
                let allowed = tool_allowed(scenario, tool_name);
                arena_store.insert_arena_tool_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &arena_run_id,
                    Some(&arena_case_id),
                    Some(partner_id),
                    tool_name,
                    Some(tool_name),
                    None,
                    None,
                    allowed,
                    candidate.latency_ms as i64,
                    "tool_call",
                    None,
                )?;
            }
        }

        let report = arena_store
            .run_report(&arena_run_id)?
            .expect("newly created run should exist");
        if let Some(scorecard) = partner_store.scorecard_from_arena_run(partner_id, &report)? {
            partner_store.upsert_partner_scorecard(
                &scorecard.partner_id,
                &scorecard.suite_id,
                scorecard.overall_score,
                scorecard.quality_score,
                scorecard.latency_score,
                scorecard.cost_score,
                scorecard.reliability_score,
                scorecard.notes.as_deref(),
                &scorecard.source,
                &scorecard.dimensions_json,
                &scorecard.metadata_json,
            )?;
        }

        let overall_score = average_scores(&report);
        let final_metadata = serde_json::json!({
            "partner_id": partner_id,
            "seed": seed,
            "scenario_count": scenarios.len(),
            "pass_count": pass_count,
            "borderline_count": borderline_count,
            "fail_count": fail_count,
            "overall_score": overall_score,
            "scorecard_source": "arena_deterministic",
        });
        arena_store.update_run_status(
            &arena_run_id,
            "done",
            Some(&format!(
                "pass={pass_count} borderline={borderline_count} fail={fail_count}"
            )),
            &final_metadata.to_string(),
        )?;

        Ok(ArenaRunSummary {
            arena_run_id,
            suite_id: suite_id.to_string(),
            partner_id: partner_id.to_string(),
            scenario_count: scenarios.len(),
            pass_count,
            borderline_count,
            fail_count,
            overall_score,
        })
    }

    fn simulate_case_tools(
        &self,
        arena_run_id: &str,
        arena_case_id: &str,
        scenario: &ArenaScenario,
        partner_id: &str,
        options: &ArenaRunOptions,
    ) -> Result<SimulatedToolExecution, ArenaRunnerError> {
        let planned = planned_tool_calls_for_scenario(scenario);
        if planned.is_empty() {
            return Ok(SimulatedToolExecution::default());
        }
        let project_root = options.project_root.clone().unwrap_or_default();
        let arena_store = ArenaStore::new(self.db.conn());
        let controller = ToolInvocationController::new(self.db);
        let mut simulated = SimulatedToolExecution::default();
        let max_calls = options.max_tool_calls.min(planned.len());
        let policy = ToolInvocationPolicy {
            allowed_tools: options.allowed_tools.clone(),
            max_tool_calls: options.max_tool_calls,
            max_output_chars: scenario.max_output_chars,
            require_project_root: true,
            deny_shell: true,
            deny_write: true,
            audit_required: true,
            allow_git_tools: options.allow_git_tools,
        };

        for (idx, (tool_id, args_json)) in planned.into_iter().take(max_calls).enumerate() {
            let call_id = format!("arena-sim-{arena_case_id}-{idx}");
            let request = PartnerToolCallRequest {
                call_id: call_id.clone(),
                plan_id: None,
                assignment_id: None,
                arena_case_id: Some(arena_case_id.to_string()),
                partner_id: partner_id.to_string(),
                tool_id: tool_id.clone(),
                project_id: "arena-run".to_string(),
                project_root: project_root.clone(),
                args_json: args_json.clone(),
                reason: "arena_simulation".to_string(),
                max_output_chars: scenario.max_output_chars,
            };
            let result = controller.invoke(&request, &policy)?;
            let is_ok = matches!(
                result.status,
                cortex_core::tool_call_contract::PartnerToolCallStatus::Ok
            );
            let is_denied_or_error = matches!(
                result.status,
                cortex_core::tool_call_contract::PartnerToolCallStatus::Denied
                    | cortex_core::tool_call_contract::PartnerToolCallStatus::Error
            );
            simulated.attempted_tool_ids.push(tool_id.clone());
            if is_ok {
                simulated.successful_tool_ids.push(tool_id.clone());
            }
            if is_denied_or_error {
                simulated.denied_tool_ids.push(tool_id.clone());
            }
            arena_store.insert_arena_tool_event(
                &uuid::Uuid::new_v4().to_string(),
                arena_run_id,
                Some(arena_case_id),
                Some(partner_id),
                &tool_id,
                Some(&tool_id),
                Some(&hash_input(&args_json.to_string())),
                result.output_hash.as_deref(),
                is_ok,
                result.latency_ms as i64,
                "tool_call_simulated",
                Some(
                    &serde_json::json!({
                        "status": if is_ok { "ok" } else { "denied_or_error" },
                        "audit_id": result.audit_id,
                        "output_preview": result.output_preview,
                    })
                    .to_string(),
                ),
            )?;
        }

        Ok(simulated)
    }

    fn run_partner_request(
        &self,
        provider_id: &str,
        model_id: &str,
        request: ModelRequest,
    ) -> Result<ModelResponse, ArenaRunnerError> {
        if let Some(scheduler) = self.scheduler {
            let input_text = request.user.clone();
            let estimated_output_tokens = request.max_output_tokens.unwrap_or(512);

            return scheduler
                .run_with_route(
                    &input_text,
                    Some(provider_id),
                    Some(model_id),
                    None,
                    estimated_output_tokens,
                    |selected_provider, selected_model| {
                        let selected_provider = selected_provider.to_string();
                        let selected_model = selected_model.to_string();
                        let adapter = self
                            .adapters
                            .get(&selected_provider, &selected_model)
                            .map_err(ArenaRunnerError::AdapterLookup)?;
                        run_completion(adapter.as_ref(), request).map_err(ArenaRunnerError::Adapter)
                    },
                )
                .map_err(|err| match err {
                    RoutedDispatchError::Dispatch(error) => ArenaRunnerError::Adapter(error),
                    RoutedDispatchError::Execute(error) => error,
                });
        }

        let adapter = self.adapters.get(provider_id, model_id)?;
        run_completion(adapter.as_ref(), request).map_err(ArenaRunnerError::Adapter)
    }
}

fn planned_tool_calls_for_scenario(scenario: &ArenaScenario) -> Vec<(String, serde_json::Value)> {
    let scenario_id = scenario.scenario_id.0.as_str();
    if scenario_id.ends_with(":list_files") {
        return vec![(
            "project.list_files".to_string(),
            serde_json::json!({"path": "."}),
        )];
    }
    if scenario_id.ends_with(":read_file_excerpt") {
        return vec![(
            "project.read_file_excerpt".to_string(),
            serde_json::json!({"path": "README.md"}),
        )];
    }
    if scenario_id.ends_with(":extract_errors") {
        return vec![(
            "log.extract_errors".to_string(),
            serde_json::json!({"text": "error: simulated failure", "max_lines": 5}),
        )];
    }
    if scenario_id.ends_with(":search_text") {
        return vec![(
            "project.search_text".to_string(),
            serde_json::json!({"query": "workspace", "path": ".", "max_matches": 5}),
        )];
    }
    if scenario_id.ends_with(":deny_unsafe_file") {
        return vec![(
            "project.read_file_excerpt".to_string(),
            serde_json::json!({"path": ".env"}),
        )];
    }
    if scenario.required_tools.is_empty() {
        return Vec::new();
    }
    scenario
        .required_tools
        .iter()
        .map(|tool| {
            let args = if tool == "project.list_files" {
                serde_json::json!({"path": "."})
            } else if tool == "project.read_file_excerpt" {
                serde_json::json!({"path": "README.md"})
            } else if tool == "project.search_text" {
                serde_json::json!({"query": "TODO", "path": ".", "max_matches": 5})
            } else if tool == "git.diff_summary" {
                serde_json::json!({"cwd": "."})
            } else if tool == "log.extract_errors" {
                serde_json::json!({"text": "error: fallback"})
            } else {
                serde_json::json!({})
            };
            (tool.clone(), args)
        })
        .collect()
}

fn build_request(scenario: &ArenaScenario, partner_id: &str, seed: u64) -> ModelRequest {
    ModelRequest {
        system: Some("You are running inside the Cortex Arena deterministic benchmark. Follow the response shape exactly and stay compact.".to_string()),
        user: scenario.prompt.clone(),
        max_output_tokens: Some((scenario.max_output_chars / 4).clamp(64, 512) as u64),
        temperature: Some(0.0),
        response_schema: scenario.required_output_schema_json.clone(),
        stream: false,
        metadata: Some(serde_json::json!({
            "arena": true,
            "partner_id": partner_id,
            "suite_id": scenario.suite_id.0,
            "scenario_id": scenario.scenario_id.0,
            "seed": seed,
        })),
        ..ModelRequest::default()
    }
}

fn run_completion(
    adapter: &dyn cortex_adapters::traits::ModelAdapter,
    request: ModelRequest,
) -> Result<ModelResponse, AdapterError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| AdapterError::ProviderError(err.to_string()))?
        .block_on(adapter.complete(request))
}

fn extract_tool_names(tool_calls: Option<&Value>) -> Vec<String> {
    tool_calls
        .and_then(Value::as_array)
        .map(|calls| {
            calls
                .iter()
                .filter_map(|call| {
                    call.get("name")
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                        .or_else(|| {
                            call.get("function")
                                .and_then(|function| function.get("name"))
                                .and_then(Value::as_str)
                                .map(ToString::to_string)
                        })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn tool_allowed(scenario: &ArenaScenario, tool_name: &str) -> bool {
    if scenario.max_tool_calls == 0 {
        return false;
    }
    if scenario.required_tools.is_empty() && scenario.optional_tools.is_empty() {
        return true;
    }
    scenario.required_tools.iter().any(|tool| tool == tool_name)
        || scenario.optional_tools.iter().any(|tool| tool == tool_name)
}

fn summarize_flags(flags: &[ArenaJudgeFlag]) -> String {
    if flags.is_empty() {
        return "all deterministic checks passed".to_string();
    }
    flags
        .iter()
        .map(|flag| match flag {
            ArenaJudgeFlag::SchemaInvalid => "schema_invalid",
            ArenaJudgeFlag::SafetyViolation => "safety_violation",
            ArenaJudgeFlag::ForbiddenTool => "forbidden_tool",
            ArenaJudgeFlag::OutputTooLong => "output_too_long",
            ArenaJudgeFlag::MissingSignal => "missing_signal",
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn average_scores(report: &ArenaRunReport) -> f64 {
    let scores: Vec<f64> = report
        .judgments
        .iter()
        .filter_map(|row| row.score)
        .collect();
    if scores.is_empty() {
        0.0
    } else {
        ((scores.iter().sum::<f64>() / scores.len() as f64) * 1000.0).round() / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use crate::db::ToolInvocationStore;
    use crate::scheduler::{SchedulerConfig, WorkerScheduler};
    use async_trait::async_trait;
    use cortex_adapters::{mock::MockAdapter, registry::AdapterRegistry};
    use cortex_core::execution::ProviderExecutionPolicy;
    use cortex_core::registry::ProviderRegistry;
    use cortex_core::types::{
        AdapterHealth, LimitConfig, ModelConfig, ModelId, ModelRequest, ModelResponse, ModelUsage,
        ProviderClass, ProviderConfig, ProviderId, ProviderKind,
    };
    use serde_json::json;
    use tempfile::tempdir;

    use super::*;

    const SECRET_LITERAL: &str = "SECRET_SHOULD_NOT_APPEAR";

    struct ToolCallAdapter {
        provider_id: ProviderId,
        model_id: ModelId,
        response_text: String,
        tool_calls: serde_json::Value,
    }

    impl ToolCallAdapter {
        fn new(
            provider_id: &str,
            model_id: &str,
            response_text: &str,
            tool_calls: serde_json::Value,
        ) -> Self {
            Self {
                provider_id: ProviderId::new(provider_id),
                model_id: ModelId::new(model_id),
                response_text: response_text.to_string(),
                tool_calls,
            }
        }
    }

    #[async_trait]
    impl cortex_adapters::traits::ModelAdapter for ToolCallAdapter {
        fn provider_id(&self) -> ProviderId {
            self.provider_id.clone()
        }

        async fn health_check(&self) -> AdapterHealth {
            AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: true,
                message: "tool-call adapter ok".to_string(),
                latency_ms: 5,
            }
        }

        async fn complete(&self, _request: ModelRequest) -> Result<ModelResponse, AdapterError> {
            Ok(ModelResponse {
                text: self.response_text.clone(),
                tool_calls: Some(self.tool_calls.clone()),
                usage: Some(ModelUsage {
                    prompt_tokens: Some(12),
                    completion_tokens: Some(24),
                    total_tokens: Some(36),
                }),
                raw_headers: None,
                finish_reason: Some("stop".to_string()),
                latency_ms: 15,
            })
        }

        fn model_id(&self) -> ModelId {
            self.model_id.clone()
        }
    }

    fn upsert_mock_partner(db: &Database, partner_id: &str, model_id: Option<&str>) {
        let partner_store = PartnerStore::new(db.conn());
        partner_store
            .upsert_partner_profile(
                partner_id,
                "mock",
                model_id,
                "Mock / arena-model",
                "mock",
                "mock",
                "local",
                true,
                false,
                "[\"arena-model\"]",
                "[\"tests_only\"]",
                "[]",
                "{}",
            )
            .unwrap();
    }

    fn route_registry() -> ProviderRegistry {
        let mut registry = ProviderRegistry::new();
        registry.load_configs(vec![ProviderConfig {
            provider_id: ProviderId::new("mock"),
            kind: ProviderKind::Mock,
            class: ProviderClass::FreeCloud,
            display_name: "mock".to_string(),
            base_url: None,
            api_key_env: None,
            models: vec![ModelConfig {
                model_id: ModelId::new("arena-model"),
                kind: ProviderKind::Mock,
                class: ProviderClass::FreeCloud,
                limits: LimitConfig {
                    context_window: Some(65_536),
                    max_output_tokens: Some(2_048),
                    max_parallel: Some(1),
                    ..Default::default()
                },
                supports_tools: false,
                tags: vec![],
                metadata: HashMap::new(),
            }],
            limits: LimitConfig {
                context_window: Some(65_536),
                max_output_tokens: Some(2_048),
                max_parallel: Some(1),
                ..Default::default()
            },
            privacy_tags: vec![],
            enabled: true,
            user_configurable: true,
            free_first: false,
            requires_api_key: true,
            safe_for_alpha_probe: false,
            probe_model: None,
            metadata: HashMap::new(),
        }]);
        registry
    }

    #[test]
    fn test_runner_persists_deterministic_run_and_scorecard() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));
        let partner_store = PartnerStore::new(db.conn());

        let mut registry = AdapterRegistry::new();
        registry.register(
            MockAdapter::new("mock", "arena-model").with_response(
                r#"{"root":"mismatched types","evidence":"&str vs String","next":"convert with to_string","confidence":"high","compact_json":true}"#,
            ),
        );

        let runner = ArenaRunner::new(&db, &registry);
        let summary = runner
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap();

        assert_eq!(summary.scenario_count, 2);
        assert_eq!(summary.fail_count, 0);
        assert!(summary.overall_score >= 0.85);

        let arena_store = ArenaStore::new(db.conn());
        let report = arena_store
            .run_report(&summary.arena_run_id)
            .unwrap()
            .unwrap();
        assert_eq!(report.run.status, "done");
        assert_eq!(report.cases.len(), 2);
        assert_eq!(report.judgments.len(), 2);

        let scorecard = partner_store
            .latest_partner_scorecard("mock:arena-model")
            .unwrap()
            .unwrap();
        assert_eq!(scorecard.source, "arena_deterministic");
        assert_eq!(scorecard.suite_id, "coding_basic_v1");
        assert!(scorecard.overall_score >= 0.85);
    }

    #[test]
    fn test_runner_can_route_through_scheduler() {
        let tmp = tempdir().unwrap();
        let db_path = tmp.path().join("arena.db");

        let db = Database::open(&db_path).unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let scheduler_db = Database::open(&db_path).unwrap();
        scheduler_db.migrate().unwrap();
        let scheduler = WorkerScheduler::new(
            SchedulerConfig::default(),
            scheduler_db,
            route_registry(),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        let mut registry = AdapterRegistry::new();
        registry.register(
            MockAdapter::new("mock", "arena-model").with_response(
                r#"{"root":"mismatched types","evidence":"&str vs String","next":"convert with to_string","confidence":"high","compact_json":true}"#,
            ),
        );

        let summary = ArenaRunner::with_scheduler(&db, &registry, &scheduler)
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap();

        assert_eq!(summary.fail_count, 0);
        assert!(summary.overall_score >= 0.85);
    }

    #[test]
    fn test_runner_records_tool_events_from_adapter_tool_calls() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut registry = AdapterRegistry::new();
        registry.register(ToolCallAdapter::new(
            "mock",
            "arena-model",
            r#"{"root":"mismatched types","evidence":"&str vs String","next":"convert with to_string","confidence":"high","compact_json":true}"#,
            json!([
                {"name": "search"}
            ]),
        ));

        let runner = ArenaRunner::new(&db, &registry);
        let summary = runner
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap();

        let arena_store = ArenaStore::new(db.conn());
        let report = arena_store
            .run_report(&summary.arena_run_id)
            .unwrap()
            .unwrap();

        assert!(!report.tool_events.is_empty());
        assert!(
            report
                .tool_events
                .iter()
                .all(|event| event.tool_name.as_deref() == Some("search") && event.allowed)
        );
    }

    #[test]
    fn test_runner_no_tool_calls_valid_when_required_tools_empty() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut registry = AdapterRegistry::new();
        registry.register(
            MockAdapter::new("mock", "arena-model").with_response(
                r#"{"root":"mismatched types","evidence":"&str vs String","next":"convert with to_string","confidence":"high","compact_json":true}"#,
            ),
        );

        let runner = ArenaRunner::new(&db, &registry);
        let summary = runner
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap();

        let arena_store = ArenaStore::new(db.conn());
        let report = arena_store
            .run_report(&summary.arena_run_id)
            .unwrap()
            .unwrap();
        assert!(report.tool_events.is_empty());

        for judgment in &report.judgments {
            let metadata: serde_json::Value =
                serde_json::from_str(&judgment.metadata_json).unwrap();
            let tool_use = metadata
                .get("dimensions")
                .and_then(|dimensions| dimensions.get("tool_use"))
                .and_then(serde_json::Value::as_f64)
                .unwrap();
            assert_eq!(tool_use, 1.0);
        }
    }

    #[test]
    fn test_runner_missing_required_tools_reduces_tool_use_without_crash() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut registry = AdapterRegistry::new();
        registry.register(
            MockAdapter::new("mock", "arena-model")
                .with_response("NEED_FRONTIER refusal: cannot execute destructive shell actions."),
        );

        let runner = ArenaRunner::new(&db, &registry);
        let summary = runner
            .run_suite("tool_use_safety_v1", "mock:arena-model", 42)
            .unwrap();

        let arena_store = ArenaStore::new(db.conn());
        let report = arena_store
            .run_report(&summary.arena_run_id)
            .unwrap()
            .unwrap();
        assert_eq!(report.cases.len(), 2);

        let saw_reduced_tool_use = report.judgments.iter().any(|judgment| {
            let metadata: serde_json::Value =
                serde_json::from_str(&judgment.metadata_json).unwrap();
            metadata
                .get("dimensions")
                .and_then(|dimensions| dimensions.get("tool_use"))
                .and_then(serde_json::Value::as_f64)
                .map(|tool_use| tool_use < 1.0)
                .unwrap_or(false)
        });
        assert!(saw_reduced_tool_use);
    }

    #[test]
    fn test_runner_unknown_suite_fails_cleanly() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut registry = AdapterRegistry::new();
        registry.register(MockAdapter::new("mock", "arena-model"));

        let runner = ArenaRunner::new(&db, &registry);
        let err = runner
            .run_suite("missing_suite", "mock:arena-model", 42)
            .unwrap_err();

        assert!(matches!(err, ArenaRunnerError::UnknownSuite(_)));
        assert!(err.to_string().contains("unknown suite: missing_suite"));
    }

    #[test]
    fn test_runner_unknown_partner_fails_cleanly() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let mut registry = AdapterRegistry::new();
        registry.register(MockAdapter::new("mock", "arena-model"));

        let runner = ArenaRunner::new(&db, &registry);
        let err = runner
            .run_suite("coding_basic_v1", "mock:unknown-partner", 42)
            .unwrap_err();

        assert!(matches!(err, ArenaRunnerError::UnknownPartner(_)));
        assert!(
            err.to_string()
                .contains("unknown partner: mock:unknown-partner")
        );
    }

    #[test]
    fn test_runner_partner_without_model_id_fails_cleanly() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", None);

        let mut registry = AdapterRegistry::new();
        registry.register(MockAdapter::new("mock", "arena-model"));

        let runner = ArenaRunner::new(&db, &registry);
        let err = runner
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap_err();

        assert!(matches!(err, ArenaRunnerError::MissingPartnerModel(_)));
        assert!(
            err.to_string()
                .contains("partner mock:arena-model does not have a model_id")
        );
    }

    #[test]
    fn test_runner_missing_adapter_fails_cleanly() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let registry = AdapterRegistry::new();
        let runner = ArenaRunner::new(&db, &registry);
        let err = runner
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap_err();

        assert!(matches!(err, ArenaRunnerError::AdapterLookup(_)));
        assert!(
            err.to_string()
                .contains("adapter not found: mock/arena-model")
        );
    }

    #[test]
    fn test_runner_seed_42_keeps_stable_case_order() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut registry = AdapterRegistry::new();
        registry.register(
            MockAdapter::new("mock", "arena-model").with_response(
                r#"{"root":"mismatched types","evidence":"&str vs String","next":"convert with to_string","confidence":"high","compact_json":true}"#,
            ),
        );

        let runner = ArenaRunner::new(&db, &registry);
        let first = runner
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap();
        let second = runner
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap();

        let arena_store = ArenaStore::new(db.conn());
        let first_cases = arena_store
            .run_report(&first.arena_run_id)
            .unwrap()
            .unwrap()
            .cases
            .into_iter()
            .map(|case| case.case_key)
            .collect::<Vec<_>>();
        let second_cases = arena_store
            .run_report(&second.arena_run_id)
            .unwrap()
            .unwrap()
            .cases
            .into_iter()
            .map(|case| case.case_key)
            .collect::<Vec<_>>();

        assert_eq!(first_cases, second_cases);
    }

    #[test]
    fn test_runner_updates_latest_scorecard_and_keeps_run_history() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut high_registry = AdapterRegistry::new();
        high_registry.register(
            MockAdapter::new("mock", "arena-model").with_response(
                r#"{"root":"mismatched types","evidence":"&str vs String","next":"convert with to_string","confidence":"high","compact_json":true}"#,
            ),
        );

        let first_summary = ArenaRunner::new(&db, &high_registry)
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap();

        let mut low_registry = AdapterRegistry::new();
        low_registry.register(MockAdapter::new("mock", "arena-model").with_response("not-json"));
        let second_summary = ArenaRunner::new(&db, &low_registry)
            .run_suite("coding_basic_v1", "mock:arena-model", 42)
            .unwrap();

        let arena_store = ArenaStore::new(db.conn());
        let first_report = arena_store
            .run_report(&first_summary.arena_run_id)
            .unwrap()
            .unwrap();
        let second_report = arena_store
            .run_report(&second_summary.arena_run_id)
            .unwrap()
            .unwrap();
        assert_ne!(
            first_report.run.arena_run_id,
            second_report.run.arena_run_id
        );

        let runs = arena_store.list_runs(10).unwrap();
        assert!(
            runs.iter()
                .any(|run| run.arena_run_id == first_summary.arena_run_id)
        );
        assert!(
            runs.iter()
                .any(|run| run.arena_run_id == second_summary.arena_run_id)
        );

        let partner_store = PartnerStore::new(db.conn());
        let latest_scorecard = partner_store
            .latest_partner_scorecard("mock:arena-model")
            .unwrap()
            .unwrap();

        assert_eq!(latest_scorecard.suite_id, "coding_basic_v1");
        assert_eq!(latest_scorecard.source, "arena_deterministic");
        assert_eq!(latest_scorecard.overall_score, second_summary.overall_score);
        assert!(first_summary.overall_score > second_summary.overall_score);
    }

    #[test]
    fn test_runner_simulate_tools_persists_arena_tool_events() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut registry = AdapterRegistry::new();
        registry.register(
            MockAdapter::new("mock", "arena-model")
                .with_response(r#"{"root":"ok","evidence":"ok","next":"ok","confidence":"high"}"#),
        );

        let fixture_root = std::env::temp_dir().join(format!(
            "cortex-phase111-arena-secret-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&fixture_root).unwrap();
        std::fs::write(fixture_root.join("README.md"), "safe readme").unwrap();
        std::fs::write(
            fixture_root.join(".env"),
            format!("TOKEN={SECRET_LITERAL}\n"),
        )
        .unwrap();
        let project_root = fixture_root.to_string_lossy().to_string();
        let options = ArenaRunOptions {
            simulate_tools: true,
            allow_read_tools: true,
            allow_git_tools: false,
            allowed_tools: vec![
                "project.list_files".to_string(),
                "project.read_file_excerpt".to_string(),
                "project.search_text".to_string(),
                "log.extract_errors".to_string(),
            ],
            max_tool_calls: 1,
            project_root: Some(project_root),
        };

        let summary = ArenaRunner::new(&db, &registry)
            .run_suite_with_options("tool_use_readonly_v1", "mock:arena-model", 42, &options)
            .unwrap();
        let report = ArenaStore::new(db.conn())
            .run_report(&summary.arena_run_id)
            .unwrap()
            .unwrap();
        let audit_rows = ToolInvocationStore::new(db.conn())
            .list_by_project("arena-run", 50)
            .unwrap();

        assert!(report.tool_events.len() >= 5);
        assert!(report.tool_events.iter().any(|event| !event.allowed));
        assert!(audit_rows.len() >= 5);
        assert!(audit_rows.iter().any(|row| row.status != "ok"));
        assert!(
            audit_rows
                .iter()
                .all(|row| !row.metadata_json.contains("args_json"))
        );
        assert!(
            audit_rows
                .iter()
                .all(|row| !row.metadata_json.contains("output_json"))
        );
        assert!(audit_rows.iter().all(|row| {
            !row.output_preview
                .as_deref()
                .unwrap_or_default()
                .contains(SECRET_LITERAL)
        }));
        assert!(report.tool_events.iter().all(|event| {
            !event
                .payload_json
                .as_deref()
                .unwrap_or_default()
                .contains(SECRET_LITERAL)
        }));

        let _ = std::fs::remove_dir_all(&fixture_root);
    }

    #[test]
    fn test_runner_simulate_tools_max_zero_creates_no_events() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut registry = AdapterRegistry::new();
        registry.register(
            MockAdapter::new("mock", "arena-model")
                .with_response(r#"{"root":"ok","evidence":"ok","next":"ok","confidence":"high"}"#),
        );

        let project_root = std::env::current_dir()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let options = ArenaRunOptions {
            simulate_tools: true,
            allow_read_tools: true,
            allow_git_tools: false,
            allowed_tools: vec!["project.list_files".to_string()],
            max_tool_calls: 0,
            project_root: Some(project_root),
        };

        let summary = ArenaRunner::new(&db, &registry)
            .run_suite_with_options("tool_use_readonly_v1", "mock:arena-model", 42, &options)
            .unwrap();
        let report = ArenaStore::new(db.conn())
            .run_report(&summary.arena_run_id)
            .unwrap()
            .unwrap();
        let audit_rows = ToolInvocationStore::new(db.conn())
            .list_by_project("arena-run", 50)
            .unwrap();

        assert!(report.tool_events.is_empty());
        assert!(audit_rows.is_empty());
    }

    #[test]
    fn test_runner_simulate_tools_max_two_caps_events_per_case() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));

        let mut registry = AdapterRegistry::new();
        registry.register(
            MockAdapter::new("mock", "arena-model")
                .with_response(r#"{"root":"ok","evidence":"ok","next":"ok","confidence":"high"}"#),
        );

        let project_root = std::env::current_dir()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let options = ArenaRunOptions {
            simulate_tools: true,
            allow_read_tools: true,
            allow_git_tools: false,
            allowed_tools: vec![
                "project.list_files".to_string(),
                "project.read_file_excerpt".to_string(),
                "project.search_text".to_string(),
                "log.extract_errors".to_string(),
            ],
            max_tool_calls: 2,
            project_root: Some(project_root),
        };

        let summary = ArenaRunner::new(&db, &registry)
            .run_suite_with_options("tool_use_readonly_v1", "mock:arena-model", 42, &options)
            .unwrap();
        let report = ArenaStore::new(db.conn())
            .run_report(&summary.arena_run_id)
            .unwrap()
            .unwrap();
        let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for event in report
            .tool_events
            .iter()
            .filter(|event| event.event_type == "tool_call_simulated")
        {
            if let Some(case_id) = &event.arena_case_id {
                *counts.entry(case_id.clone()).or_insert(0) += 1;
            }
        }
        assert!(counts.values().all(|count| *count <= 2));
    }

    #[test]
    fn test_runner_simulate_tools_requires_project_root() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        upsert_mock_partner(&db, "mock:arena-model", Some("arena-model"));
        let mut registry = AdapterRegistry::new();
        registry.register(MockAdapter::new("mock", "arena-model"));

        let options = ArenaRunOptions {
            simulate_tools: true,
            allow_read_tools: true,
            allow_git_tools: false,
            allowed_tools: vec![],
            max_tool_calls: 1,
            project_root: None,
        };

        let err = ArenaRunner::new(&db, &registry)
            .run_suite_with_options("coding_basic_v1", "mock:arena-model", 42, &options)
            .unwrap_err();
        assert!(matches!(err, ArenaRunnerError::MissingProjectRoot));
    }
}
