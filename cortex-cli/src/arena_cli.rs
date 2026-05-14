use crate::*;

pub(crate) fn handle_action(action: ArenaAction) -> anyhow::Result<()> {
    match action {
        ArenaAction::Init => {
            let db = open_db()?;
            let _store = ArenaStore::new(db.conn());
            println!("arena_storage: ready");
            println!("tables: arena_runs, arena_cases, arena_judgments, arena_tool_events");
        }
        ArenaAction::ListSuites => {
            for suite in list_builtin_suites() {
                println!(
                    "{}\tscenarios={}\tseed={}\t{}",
                    suite.suite_id.0, suite.scenario_count, suite.default_seed, suite.description
                );
            }
        }
        ArenaAction::Run {
            suite,
            partner_id,
            seed,
            provider_mode,
            allow_read_tools,
            allowed_tools,
            max_tool_calls,
            simulate_tools,
            project_root,
        } => {
            if simulate_tools && !allow_read_tools {
                anyhow::bail!(
                    "arena simulate-tools requires --allow-read-tools to enable controlled read-only calls"
                );
            }
            let resolved_max_tool_calls =
                resolve_arena_max_tool_calls(simulate_tools, max_tool_calls);
            let db = open_db()?;
            let registry = runtime_registry(&db)?;
            let scheduler_registry = runtime_registry(&db)?;
            let policy = provider_execution_policy(&provider_mode)?;
            let mut adapters = AdapterRegistry::from_provider_registry(&registry, &policy)?;
            ensure_arena_partner_adapter(
                &db,
                &mut adapters,
                &partner_id,
                !matches!(policy.mode, ProviderExecutionMode::RealOnly),
            )?;
            let scheduler = WorkerScheduler::new(
                SchedulerConfig::default(),
                open_db()?,
                scheduler_registry,
                policy.clone(),
            )?;
            let runner = ArenaRunner::with_scheduler(&db, &adapters, &scheduler);
            let summary = runner.run_suite_with_options(
                &suite,
                &partner_id,
                seed,
                &ArenaRunOptions {
                    simulate_tools,
                    allow_read_tools,
                    allow_git_tools: allowed_tools.iter().any(|tool| tool == "git.diff_summary"),
                    allowed_tools,
                    max_tool_calls: resolved_max_tool_calls,
                    project_root,
                },
            )?;

            println!("run_id: {}", summary.arena_run_id);
            println!("suite: {}", summary.suite_id);
            println!("partner: {}", summary.partner_id);
            println!("seed: {}", seed);
            println!("scenarios: {}", summary.scenario_count);
            println!("pass: {}", summary.pass_count);
            println!("borderline: {}", summary.borderline_count);
            println!("fail: {}", summary.fail_count);
            println!("overall: {:.3}", summary.overall_score);
            if simulate_tools && resolved_max_tool_calls == 0 {
                println!("note: no simulated tool calls executed because max_tool_calls=0");
            }
        }
        ArenaAction::Report { run_id } => {
            let db = open_db()?;
            let arena_store = ArenaStore::new(db.conn());
            let report = load_arena_report(&arena_store, &run_id)?;
            let scorecard_source = arena_report_scorecard_source(&report);
            let output = render_arena_report(&db, &report, &run_id, scorecard_source);
            println!("{}", output);
        }
        ArenaAction::SeedScorecard {
            partner_id,
            suite,
            overall,
        } => {
            let db = open_db()?;
            let partner_store = PartnerStore::new(db.conn());
            seed_synthetic_scorecard(&partner_store, &partner_id, &suite, overall)?;

            println!("seeded_scorecard: {}", partner_id);
            println!("suite: {}", suite);
            println!("overall: {:.2}", overall);
        }
    }

    Ok(())
}
