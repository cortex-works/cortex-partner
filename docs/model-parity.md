# Model Parity

Phase 1.70 keeps partner model reporting runtime-derived and ties the `v0.1.0-alpha.2` release truth table to both the safe proofs and the latest live provider evidence.

The partner CLI and dashboard now derive model parity from three runtime inputs:

- provider and model configuration in `config/default-providers.json`
- native tool capability exported by `cortex-cli/src/dynamic_tools.rs`
- recent probe observations stored in the local SQLite database

## Commands

Use these commands to inspect the current state:

```bash
cargo run --bin cortex -- partner models --json
cargo run --bin cortex -- partner provider-parity --json
cargo run --bin cortex -- partner provider-quality --json
cargo run --bin cortex -- tools native-capabilities --json
```

## Quality Labels

- `good`: tool-capable model with either a healthy probe or a trusted local path
- `usable`: tool-capable model that is configured but not yet proven healthy in the latest probe history
- `model_not_found`: latest live provider evidence says the configured model is unavailable
- `rate_limited`: latest live provider evidence hit a provider rate limit
- `deprecated`: model still available but should be migrated away from
- `unsupported_tools`: model cannot participate in the native read-only tool loop
- `empty_output`: model is known to be unstable for useful partner responses

## Current Expectations

- safe proof passes without cloud calls; optional live provider proof remains env-gated
- runtime model inventory now prefers `ollama/qwen3.5:4b` as the primary local alpha model
- explicit live workflow dogfood uses `ollama/qwen3.5:4b` when that local model is installed
- `ollama/qwen3.5:4b` is a live `success` in the current evidence set
- Groq and Cerebras run through the shared OpenAI-compatible tool loop
- `groq/llama-3.3-70b-versatile` is a live `success` in the current evidence set
- Gemini 2.5 models expose native function calling
- `gemini/gemini-2.5-flash-lite` is currently `rate_limited` in the live evidence
- `gemini-2.0-flash-lite` remains explicitly unsupported for native tools
- `openrouter/free` remains classified as `empty_output` for recommendation purposes; use a named model instead
- `cerebras/gpt-oss-120b` is currently classified as unavailable from live evidence
- `openrouter/meta-llama/llama-3.2-3b-instruct:free` is currently classified as unavailable from live evidence
- deprecated models such as `cerebras/llama3.1-8b` are no longer recommended for tool workflows

## Safety

Partner model parity does not expose secrets.

- API keys are never printed
- native tools remain read-only
- sensitive files such as `.env`, `.pem`, `.key`, `.npmrc`, and `.netrc` stay blocked by the shared tool executor