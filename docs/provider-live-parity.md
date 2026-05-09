# Provider Live Parity

Phase 1.70 provides the live provider truth table for the `v0.1.0-alpha.2` local alpha release and fixes the Ollama qwen native-loop replay bug found in live dogfood.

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

| Provider | Safe Status | Live Status | Notes |
|---|---|---|---|
| Ollama / `qwen3.5:4b` | local workflow path covered by safe proof | `success` | rerun after the Phase 1.70 tool-history bugfix |
| Groq / `llama-3.3-70b-versatile` | schema export + loop implemented | `success` | current healthy OpenAI-compatible path |
| Cerebras / `gpt-oss-120b` | schema export + loop implemented | `model_not_found` | configured model unavailable in the latest live proof |
| Gemini / `gemini-2.5-flash-lite` | function-calling path implemented | `rate_limited` | preferred Gemini tool path when quota is available |
| Gemini / `gemini-2.0-flash-lite` | unsupported_tools | not attempted in live workflow path | function calling not supported |
| OpenRouter / `meta-llama/llama-3.2-3b-instruct:free` | schema export + loop implemented | `model_not_found` | named free model still requires manual selection |
| OpenRouter / `openrouter/free` | empty_output, not recommended | `success` | generic free route can answer but remains unstable and demoted for tool workflows |

## Current Phase 1.70 Status

- safe provider loop evidence: complete
- live provider evidence: classified and stored per provider when explicitly enabled
- no API key values in logs, screenshots, or packaged review artifacts