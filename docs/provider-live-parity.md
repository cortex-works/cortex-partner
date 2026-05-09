# Provider Live Parity

Phase 1.68 tracks provider-by-provider native tool loop evidence separately from static parity.

## Safe Status

- Safe proofs derive from runtime CLI outputs:
  - `cortex tools native-capabilities --json`
  - `cortex partner provider-parity --json`
  - `cortex partner provider-quality --json`
- Safe mode does not call cloud providers.
- Safe mode must confirm:
  - Ollama native loop implemented
  - Groq, Cerebras, and OpenRouter expose OpenAI-compatible tool schemas
  - Gemini 2.5 exposes function declarations
  - Gemini 2.0 is unsupported for tool workflows
  - deprecated and empty-output models are not recommended for tool workflows

## Live Gates

Live provider loop checks run only when all of the following are true:

- `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true`
- `CORTEX_ENABLE_REAL_PROVIDERS=true`
- `CORTEX_ENABLE_REAL_EXECUTION=true`

When any gate is false, live parity remains `env-gated` rather than silently passing.

## Provider Matrix

- Ollama: local native loop expected to work with installed local models
- Groq: OpenAI-compatible tool loop, live status depends on key and provider availability
- Cerebras: OpenAI-compatible tool loop, deprecated `llama3.1-8b` excluded from recommendation
- Gemini 2.5: function-calling path implemented
- Gemini 2.0: unsupported for tool workflows
- OpenRouter named free model: model-dependent but valid for parity checks
- OpenRouter `openrouter/free`: excluded from recommendation because of empty-output risk