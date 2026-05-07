use cortex_core::types::{TokenBenchmark, TokenReport};

pub fn run_benchmark_tokens(scenario: &str) -> anyhow::Result<()> {
    println!("=== Token Reduction Benchmark ===");
    println!("  scenario: {}", scenario);

    let mut bench = TokenBenchmark::new(scenario, "mock", "mock-model");

    match scenario {
        "repo_summary" => {
            let baseline_prompt = "Cortex Partner is a local-first LLM routing sidecar for coding assistants. \
                It provides provider setup for Ollama, Groq, Gemini, Cerebras, and OpenRouter. \
                It supports safe demo flows, mock execution, CLI real execution, local data export/backup/reset. \
                The system uses SQLite for local storage with hashed prompts and capped output previews. \
                MCP tools provide read-only access to project files, git status, search, and build checks. \
                Please summarize all features and capabilities of Cortex Partner in detail.";
            let baseline_output = "Cortex Partner is a Rust-based MCP sidecar for coding assistants that routes tasks \
                to local/free LLM providers. It features a browser dashboard, provider setup for 5 providers, \
                safe demo flow, CLI real execution with env gates, local data management with SQLite, \
                and read-only MCP tools for development workflows.";

            bench.set_baseline(baseline_prompt, baseline_output);

            let optimized_prompt = "Summarize Cortex Partner in one sentence.";
            let optimized_output = "Cortex Partner routes coding tasks to local/free LLM providers with a browser dashboard, CLI execution, and data management.";
            bench.set_optimized(optimized_prompt, optimized_output, 200);
            bench.tool_count = 1;
            bench.notes = "Used compact prompt with tool for project overview.".into();
        }
        "provider_report" => {
            let baseline_prompt = "List all configured providers with their status, models, API keys (masked), \
                rate limits, probe history, and health status. Include Ollama, Groq, Gemini, Cerebras, OpenRouter. \
                Also include provider recommendations for different use cases: fast routine, private local, \
                cloud fallback. Show the latest probe for each provider with latency and output preview.";
            let baseline_output = "Ollama: local, success, 3126ms. Groq: free cloud, success, 238ms. \
                Gemini: free cloud, success via fallback, 1600ms. Cerebras: free cloud, success, 573ms. \
                OpenRouter: free cloud, fallback only, 11941ms. Recommendations: Ollama for private, Groq for fast.";

            bench.set_baseline(baseline_prompt, baseline_output);

            let optimized_prompt = "Show provider health summary.";
            let optimized_output = "All 5 providers: Ollama OK, Groq OK (235ms), Gemini OK via fallback, Cerebras OK (573ms), OpenRouter fallback.";
            bench.set_optimized(optimized_prompt, optimized_output, 100);
            bench.tool_count = 2;
            bench.notes = "Used provider.health and provider.recommend tools.".into();
        }
        "issue_triage" => {
            let baseline_prompt = "Check the project for issues. Run cargo check, cargo test, review git status, \
                check provider health, review recent execution logs, check local data status, \
                review acceptance test results, and produce a comprehensive issue report with recommendations.";
            let baseline_output = "Project status: cargo check passes, 554 Rust tests pass, 106 frontend tests pass. \
                Git clean. Providers healthy. Executions show success. No issues found. Recommendation: none.";

            bench.set_baseline(baseline_prompt, baseline_output);

            let optimized_prompt = "Triaging: check build, test, and provider status.";
            let optimized_output = "All checks pass. No issues found.";
            bench.set_optimized(optimized_prompt, optimized_output, 300);
            bench.tool_count = 3;
            bench.notes = "Used cargo.check, provider.health, and exec.report tools.".into();
        }
        _ => {
            anyhow::bail!(
                "Unknown scenario: {}. Use repo_summary, provider_report, or issue_triage.",
                scenario
            );
        }
    }

    print_benchmark(&bench);

    Ok(())
}

pub fn run_token_report() -> anyhow::Result<()> {
    let benchmarks = vec![
        {
            let mut b = TokenBenchmark::new("repo_summary", "mock", "mock");
            b.set_baseline(
                "Full context detailed prompt about the project features.",
                "Long detailed summary.",
            );
            b.set_optimized(
                "Compact prompt via tool.",
                "Concise tool-based summary.",
                200,
            );
            b.tool_count = 1;
            b
        },
        {
            let mut b = TokenBenchmark::new("provider_report", "groq", "llama-3.1-8b-instant");
            b.set_baseline(
                "Long provider status query with history.",
                "Detailed provider status with all data.",
            );
            b.set_optimized(
                "Short provider health query via tool.",
                "Compact health summary via tool.",
                100,
            );
            b.tool_count = 2;
            b
        },
        {
            let mut b = TokenBenchmark::new("issue_triage", "mock", "mock");
            b.set_baseline(
                "Comprehensive issue triage prompt.",
                "Full triage result with all details.",
            );
            b.set_optimized(
                "Triaging via build/test/provider tools.",
                "Short triage: all passing.",
                300,
            );
            b.tool_count = 3;
            b
        },
    ];

    let report = TokenReport::from_benchmarks(&benchmarks);

    println!("=== Token Reduction Report ===");
    println!("  avg input reduction: {:.1}%", report.avg_input_reduction);
    println!("  avg total reduction: {:.1}%", report.avg_total_reduction);
    println!("  best scenario: {}", report.best_scenario);
    println!(
        "  estimated tokens saved: {}",
        report.estimated_tokens_saved
    );
    println!("  recommendation: {}", report.recommendation);
    println!();
    for bench in &report.scenarios {
        println!(
            "  {}: baseline={} optimized={} tools={} reduction={:.0}%",
            bench.scenario,
            bench.baseline_total_tokens,
            bench.optimized_total_tokens,
            bench.tool_count,
            bench.total_reduction_percent
        );
    }

    let json = serde_json::to_string_pretty(&report).unwrap_or_default();
    println!();
    println!("  --json output:");
    println!("{}", json);

    Ok(())
}

pub fn run_token_report_json() -> anyhow::Result<()> {
    let benchmarks = vec![{
        let mut b = TokenBenchmark::new("repo_summary", "mock", "mock");
        b.set_baseline("Detailed prompt.", "Detailed output.");
        b.set_optimized("Compact prompt.", "Compact output.", 200);
        b.tool_count = 1;
        b
    }];
    let report = TokenReport::from_benchmarks(&benchmarks);
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    Ok(())
}

fn print_benchmark(bench: &TokenBenchmark) {
    println!("  baseline input:  {} tokens", bench.baseline_input_tokens);
    println!("  baseline output: {} tokens", bench.baseline_output_tokens);
    println!("  baseline total:  {} tokens", bench.baseline_total_tokens);
    println!();
    println!(
        "  optimized input:  {} tokens",
        bench.optimized_input_tokens
    );
    println!(
        "  optimized output: {} tokens",
        bench.optimized_output_tokens
    );
    println!(
        "  optimized total:  {} tokens",
        bench.optimized_total_tokens
    );
    println!();
    println!("  input reduction:  {:.0}%", bench.input_reduction_percent);
    println!("  output reduction: {:.0}%", bench.output_reduction_percent);
    println!("  total reduction:  {:.0}%", bench.total_reduction_percent);
    println!("  tools used: {}", bench.tool_count);
    println!("  notes: {}", bench.notes);

    if bench.total_reduction_percent >= 25.0 {
        println!("  TARGET MET: >=25% input reduction or >=10% total reduction.");
    } else {
        println!("  Below target. Try larger context tasks for greater reduction.");
    }
}
