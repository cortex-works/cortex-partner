# Provider Model Selection

Phase 1.69 keeps provider/model selection runtime-derived and aligns recommendation text with safe and live parity proofs.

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

- Local repository-oriented tasks prefer Ollama when the model is installed
- Cloud-oriented reporting tasks prefer the healthiest free provider with native tool support
- Probe success raises a model above an unproven but merely configured peer
- Missing API keys do not leak into output; they only lower recommendation strength
- Gemini 2.0 tool calling stays blocked even if the API key is present
- `openrouter/free` is intentionally deprioritized behind named free models
- deprecated models are explicitly marked as poor tool-workflow choices instead of receiving generic key prompts

## Phase 1.69 Status

- Ollama recommendation/default local model is normalized to `qwen3.5:4b`
- `llama3.2` remains supported but demoted behind `qwen3.5:4b`
- live provider/model evidence is now captured with classified outcomes when env gates are enabled
- dashboard parity views still use runtime helpers, while phase dogfood summaries remain artifact-driven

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