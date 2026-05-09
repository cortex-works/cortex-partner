# Provider Model Selection

Phase 1.70 keeps provider/model selection runtime-derived and aligns the `v0.1.0-alpha.1` release recommendation text with the latest live provider evidence when that evidence exists.

The partner CLI ranks providers and models using:

- native tool-loop support
- recent probe success or failure
- local versus cloud preference for the requested use case
- model degradations such as `deprecated`, `unsupported_tools`, and `empty_output`

## Commands

```bash
cargo run --bin cortex -- partner recommend-provider --use-case repo_summary --json
cargo run --bin cortex -- partner auto-select --use-case diff_triage --json
cargo run --bin cortex -- provider health --json
cargo run --bin cortex -- provider probe-history
```

## Selection Rules

- Local repository-oriented tasks prefer Ollama `qwen3.5:4b` when it is installed
- Cloud-oriented reporting tasks prefer the healthiest free provider with native tool support
- Probe success raises a model above an unproven but merely configured peer
- Missing API keys do not leak into output; they only lower recommendation strength
- Gemini 2.0 tool calling stays blocked even if the API key is present
- `openrouter/free` is intentionally deprioritized even when a named free model is unavailable
- deprecated models are explicitly marked as poor tool-workflow choices instead of receiving generic key prompts
- latest live evidence can downgrade a configured model to `model_not_found` or `rate_limited`

## Current RC Status

- safe AUTO/HYBRID/provider recommendation dogfood is green
- `ollama/qwen3.5:4b` is the current primary local selection
- `groq/llama-3.3-70b-versatile` is the current healthy cloud fallback
- `ollama/qwen3.5:4b` has live native-tool success in the current proof set
- `groq/llama-3.3-70b-versatile` has live native-tool success in the current proof set
- `cerebras/gpt-oss-120b` is currently classified as `model_not_found`
- `gemini/gemini-2.5-flash-lite` is currently classified as rate-limited from the latest live proof
- `openrouter/meta-llama/llama-3.2-3b-instruct:free` is currently classified as unavailable and requires manual model selection
- `openrouter/free` remains unstable and demoted even when it returns a final answer in a live run
- dashboard parity views still use the same runtime helpers, but phase dogfood log summaries are not yet shown in the UI

## Dashboard

The dashboard model inventory and partner parity views now read from the same partner reporting helpers as the CLI.

That means the following surfaces stay aligned:

- `/api/models`
- `/api/partner/auto-select`
- `/api/partner/hybrid-plan`
- `/api/partner/parity`

If a provider recommendation looks wrong, rerun a safe probe first:

```bash
CORTEX_ENABLE_REAL_PROVIDERS=true cargo run --bin cortex -- provider probe --provider groq --try-fallbacks
```