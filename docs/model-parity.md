# Model Parity

Phase 1.68 keeps partner model reporting runtime-derived and ties it to the safe dogfood and provider loop matrix proofs.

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
- `deprecated`: model still available but should be migrated away from
- `unsupported_tools`: model cannot participate in the native read-only tool loop
- `empty_output`: model is known to be unstable for useful partner responses

## Current Expectations

- safe proof passes without cloud calls; optional live provider proof remains env-gated
- runtime model inventory prefers `qwen3.5:4b` as the Local Alpha Ollama default when available
- `llama3.2` remains supported as a fallback local Ollama model
- explicit live workflow dogfood uses `ollama/qwen3.5:4b` when that local model is installed
- Groq and Cerebras run through the shared OpenAI-compatible tool loop
- Gemini 2.5 models expose native function calling
- `gemini-2.0-flash-lite` remains explicitly unsupported for native tools
- `openrouter/free` remains classified as `empty_output`; use a named model instead
- deprecated models such as `cerebras/llama3.1-8b` are no longer recommended for tool workflows

## Safety

Partner model parity does not expose secrets.

- API keys are never printed
- native tools remain read-only
- sensitive files such as `.env`, `.pem`, `.key`, `.npmrc`, and `.netrc` stay blocked by the shared tool executor