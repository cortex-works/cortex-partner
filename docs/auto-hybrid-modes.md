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

- `repo_summary`: `project.files.list`, `project.git.status`
- `diff_triage`: `project.git.status`, `project.git.diff_summary`
- `provider_report`: `cortex.provider.health`
- `coding_help_readonly`: `project.search_text`, `project.files.read`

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