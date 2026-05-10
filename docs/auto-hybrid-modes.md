# AUTO and HYBRID Modes

`AUTO` and `HYBRID` now use the same runtime-derived provider inventory as partner parity and the dashboard.

## AUTO

`AUTO` picks a provider and model for a use case.

```bash
cargo run --bin cortex -- partner auto-select --use-case repo_summary --json
```

Selection prefers:

- local native tools for repository-heavy tasks, currently `ollama/qwen3.5:4b`
- healthy probed cloud providers for reporting tasks
- models without `deprecated`, `unsupported_tools`, `empty_output`, `model_not_found`, or `rate_limited` penalties

## HYBRID

`HYBRID` keeps the model selection from `AUTO` but also adds a read-only tool plan.

```bash
cargo run --bin cortex -- partner hybrid-plan --use-case diff_triage --json
```

Common tool plans:

- `repo_summary`: `project.git.status`, `project.files.list`, `project.search_text`
- `diff_triage`: `project.git.status`, `project.git.diff_summary`
- `bug_investigation_readonly`: `project.search_text`, `project.files.read`
- `failing_test_triage`: `project.search_text`, `project.files.read`
- `code_search_and_explain`: `project.search_text`, `project.files.read`
- `provider_health_report`: `cortex.provider.health`
- `release_readiness_check`: `project.git.status`, `project.files.read`, `project.search_text`
- `docs_consistency_check`: `project.search_text`, `project.files.read`
- `dependency_surface_review`: `project.files.read`, `project.search_text`
- `mcp_tool_audit`: `project.files.read`, `project.search_text`

## Budget-Aware Route

The newer `plan`, `budget`, and `route` commands expose the deterministic partner sidecar surface directly.

Use `plan` to inspect workflow/tool selection before any context pack is built:

```bash
cargo run --bin cortex -- partner plan --workflow repo_summary --json
cargo run --bin cortex -- partner plan --workflow diff_triage --json
```

Use `budget` to inspect the compact context pack independently, including explicit input caps:

```bash
cargo run --bin cortex -- partner budget --workflow repo_summary --json
cargo run --bin cortex -- partner budget --workflow diff_triage --max-input-tokens 2000 --json
```

`route` combines workflow classification, compact context budgeting, and provider selection into one AUTO/HYBRID result:

```bash
cargo run --bin cortex -- partner route --workflow repo_summary --json
cargo run --bin cortex -- partner route --workflow diff_triage --json
cargo run --bin cortex -- partner route --workflow provider_health_report --json
```

Route output includes `selected_provider`, `selected_model`, `selected_mode`, `tools_first`, `reason`, `fallback_chain`, `rejected_candidates`, and `budget_decision`. Repository-heavy workflows prefer local Ollama when usable, then Groq as the healthy cloud fallback. Candidates are rejected or demoted when recent evidence reports `rate_limited`, `model_not_found`, `unsupported_tools`, missing API keys, or unstable `openrouter/free`.

The browser dashboard now surfaces the same `plan`, `budget`, and `route` data in a read-only `Partner Planner Readiness` panel. The panel keeps workflow selection, omitted-item review, and fallback-chain review local to the dashboard and does not run live providers or real execution.

`./scripts/partner-command-surface-proof.sh` is the normal-mode CLI proof for these surfaces. `./scripts/partner-context-budget-proof.sh` and `./scripts/token-optimization-proof.sh` extend that baseline with route, override, and compact-token checks. The default browser-safe harness entrypoint is `./scripts/normal-verify.sh --fast --serial-rust`, and the standalone dashboard spot check is `CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh`.

## Native Tool Loops

The provider-aware native loop is now shared across:

- Ollama
- Groq
- Cerebras
- OpenRouter named models
- Gemini 2.5 models

Gemini 2.0 Flash Lite is still rejected because function calling is not supported on that path.

Latest live-evidence note:
- Groq remains the healthy cloud fast path.
- Gemini 2.5 may be temporarily deprioritized when the latest live proof is rate-limited.
- Cerebras `gpt-oss-120b` and the OpenRouter named free model are currently deprioritized when the latest live proof reports model unavailability.

## Live Dogfood

The live provider dogfood script is safe by default and only runs when all three provider gates are enabled:

```bash
CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/live-provider-dogfood.sh
```

The live partner workflow dogfood script adds its own workflow gate:

```bash
CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/live-partner-workflow-dogfood.sh --json
```

Without those gates, safe proof stays local-only and records live dogfood as `env-gated` or `not_run` instead of consuming quota.