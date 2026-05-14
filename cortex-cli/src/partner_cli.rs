use crate::*;

pub(crate) fn handle_action(action: PartnerAction) -> anyhow::Result<()> {
    match action {
        PartnerAction::Sync => {
            let db = open_db()?;
            let registry = runtime_registry(&db)?;
            let synced = sync_partner_profiles(&db, &registry)?;
            let cli_registry = load_cli_engine_registry()?;
            let cli_synced = sync_cli_engine_partner_profiles(&db, &cli_registry)?;

            println!("synced_partners: {}", synced + cli_synced);
            println!("provider_models: {}", synced);
            println!("cli_engines: {}", cli_synced);
        }
        PartnerAction::List => {
            let db = open_db()?;
            let store = PartnerStore::new(db.conn());
            let profiles = store.list_partner_profiles(500)?;

            if profiles.is_empty() {
                println!("No partner profiles found");
            }

            for profile in &profiles {
                println!("partner_id: {}", profile.partner_id);
                println!("display_name: {}", profile.display_name);
                println!("provider_id: {}", profile.provider_id);
                println!("model_id: {}", profile.model_id.as_deref().unwrap_or("none"));
                println!("partner_kind: {}", profile.partner_kind);
                println!("provider_kind: {}", profile.provider_kind);
                println!("provider_class: {}", profile.provider_class);
                println!("enabled: {}", profile.enabled);
                println!("supports_tools: {}", profile.supports_tools);
                println!("recommended_roles: {}", profile.recommended_roles_json);
                println!("avoid_roles: {}", profile.avoid_roles_json);
                println!("---");
            }
        }
        PartnerAction::Profile { partner_id } => {
            let db = open_db()?;
            let store = PartnerStore::new(db.conn());
            let profile = store
                .get_partner_profile(&partner_id)?
                .ok_or_else(|| anyhow::anyhow!("partner not found: {}", partner_id))?;
            let latest_scorecard = store.latest_partner_scorecard(&partner_id)?;
            let (recommended_roles, avoid_roles) =
                recommendation_roles(&profile, latest_scorecard.as_ref());

            println!("partner_id: {}", profile.partner_id);
            println!("display_name: {}", profile.display_name);
            println!("provider_id: {}", profile.provider_id);
            println!("model_id: {}", profile.model_id.as_deref().unwrap_or("none"));
            println!("partner_kind: {}", profile.partner_kind);
            println!("provider_kind: {}", profile.provider_kind);
            println!("provider_class: {}", profile.provider_class);
            println!("enabled: {}", profile.enabled);
            println!("supports_tools: {}", profile.supports_tools);
            println!(
                "model_ids: {}",
                format_string_list(&parse_string_list(&profile.model_ids_json))
            );
            println!("recommended_roles: {}", format_string_list(&recommended_roles));
            println!("avoid_roles: {}", format_string_list(&avoid_roles));

            if let Some(scorecard) = latest_scorecard.as_ref() {
                println!("latest_suite: {}", scorecard.suite_id);
                println!("latest_overall: {:.2}", scorecard.overall_score);
                println!("latest_source: {}", scorecard.source);
                println!(
                    "latest_dimensions: {}",
                    format_score_dimensions(&effective_score_dimensions(scorecard))
                );
                if let Some(warning) = synthetic_scorecard_warning(Some(scorecard)) {
                    println!("scorecard_warning: {}", warning);
                }
            }
        }
        PartnerAction::Scorecards { partner_id } => {
            let db = open_db()?;
            let store = PartnerStore::new(db.conn());
            let scorecards = store.list_partner_scorecards(&partner_id, 20)?;

            if scorecards.is_empty() {
                println!("No scorecards found for {}", partner_id);
            }

            for scorecard in &scorecards {
                let dimensions = effective_score_dimensions(scorecard);
                println!(
                    "suite={} overall={:.2} quality={} latency={} cost={} reliability={} source={}",
                    scorecard.suite_id,
                    scorecard.overall_score,
                    scorecard
                        .quality_score
                        .map(|value| format!("{value:.2}"))
                        .unwrap_or_else(|| "n/a".to_string()),
                    scorecard
                        .latency_score
                        .map(|value| format!("{value:.2}"))
                        .unwrap_or_else(|| "n/a".to_string()),
                    scorecard
                        .cost_score
                        .map(|value| format!("{value:.2}"))
                        .unwrap_or_else(|| "n/a".to_string()),
                    scorecard
                        .reliability_score
                        .map(|value| format!("{value:.2}"))
                        .unwrap_or_else(|| "n/a".to_string()),
                    scorecard.source,
                );
                println!("  dimensions: {}", format_score_dimensions(&dimensions));
                if let Some(notes) = &scorecard.notes {
                    println!("  notes: {}", notes);
                }
            }
        }
        PartnerAction::Recommend { partner_id } => {
            let db = open_db()?;
            let store = PartnerStore::new(db.conn());
            let profile = store
                .get_partner_profile(&partner_id)?
                .ok_or_else(|| anyhow::anyhow!("partner not found: {}", partner_id))?;
            let latest_scorecard = store.latest_partner_scorecard(&partner_id)?;
            let (recommended_roles, avoid_roles) =
                recommendation_roles(&profile, latest_scorecard.as_ref());

            println!("Partner: {}", profile.display_name);
            println!(
                "Model: {}",
                profile.model_id.as_deref().unwrap_or("unknown")
            );
            println!("Use for: {}", format_string_list(&recommended_roles));
            println!("Avoid for: {}", format_string_list(&avoid_roles));

            if let Some(scorecard) = latest_scorecard.as_ref() {
                let dimensions = effective_score_dimensions(scorecard);
                if let Some(warning) = synthetic_scorecard_warning(Some(scorecard)) {
                    println!("{}", warning);
                }
                println!(
                    "Recommendation: {} ({:.2} on {})",
                    score_recommendation_label(scorecard.overall_score),
                    scorecard.overall_score,
                    scorecard.suite_id,
                );
                println!(
                    "Recommendation confidence: {}",
                    recommendation_confidence(Some(scorecard))
                );
                println!("Dimensions: {}", format_score_dimensions(&dimensions));
            } else {
                println!("Recommendation: needs_benchmark");
                println!("Recommendation confidence: low");
            }
        }
        PartnerAction::BenchmarkTokens {
            scenario,
            use_tools,
            large,
            partner_workflow,
            json,
        } => {
            if partner_workflow {
                token_bench::run_benchmark_partner_workflow(&scenario, json)?;
            } else if large {
                token_bench::run_benchmark_large(&scenario, json)?;
            } else if use_tools {
                token_bench::run_benchmark_with_tools(&scenario)?;
            } else {
                token_bench::run_benchmark_tokens(&scenario)?;
            }
        }
        PartnerAction::TokenReport { json } => {
            if json {
                token_bench::run_token_report_json()?;
            } else {
                token_bench::run_token_report()?;
            }
        }
        PartnerAction::Run {
            text,
            mock_tools,
            tools,
            dry_run,
            provider,
            model,
            native_tools,
        } => {
            if dry_run {
                partner_workflow::run_partner_dry_run(&text)?;
            } else if native_tools {
                let provider = provider.as_deref().unwrap_or("ollama");
                partner_workflow::run_partner_with_tools(&text, provider, &model, true)?;
            } else if tools || mock_tools {
                partner_workflow::run_partner_mock_tools(&text)?;
            } else {
                println!("Use --mock-tools, --tools, or --dry-run.");
            }
        }
        PartnerAction::ProviderParity { json } => {
            partner_workflow::run_provider_parity(json)?;
        }
        PartnerAction::ProviderQuality { json } => {
            partner_workflow::run_provider_quality(json)?;
        }
        PartnerAction::Workflow {
            use_case,
            all,
            mock_tools,
            compact,
            verbose_tools,
            json,
        } => {
            partner_workflow::run_workflow(
                use_case.as_deref().unwrap_or("repo_summary"),
                mock_tools,
                all,
                json,
                compact,
                verbose_tools,
            )?;
        }
        PartnerAction::Plan {
            text,
            workflow,
            json,
        } => {
            partner_workflow::run_plan(text.as_deref(), workflow.as_deref(), json)?;
        }
        PartnerAction::Budget {
            workflow,
            max_input_tokens,
            json,
        } => {
            partner_workflow::run_budget(&workflow, max_input_tokens, json)?;
        }
        PartnerAction::Route {
            workflow,
            max_input_tokens,
            json,
        } => {
            partner_workflow::run_route(&workflow, max_input_tokens, json)?;
        }
        PartnerAction::QualityMatrix { json } => {
            partner_workflow::run_quality_matrix(json)?;
        }
        PartnerAction::RecommendProvider { use_case, json } => {
            partner_workflow::run_recommend_provider(&use_case, json)?;
        }
        PartnerAction::Models { provider, json } => {
            partner_workflow::run_models_list(provider.as_deref(), json)?;
        }
        PartnerAction::AutoSelect { use_case, json } => {
            partner_workflow::run_auto_select(&use_case, json)?;
        }
        PartnerAction::HybridPlan { use_case, json } => {
            partner_workflow::run_hybrid_plan(&use_case, json)?;
        }
    }

    Ok(())
}
