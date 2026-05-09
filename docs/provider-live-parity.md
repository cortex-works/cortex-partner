# Provider Live Parity

Phase 1.70 tracks provider-by-provider native tool loop evidence separately from static parity and fixes the Ollama qwen native-loop replay bug found in live dogfood.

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
| Ollama / `qwen3.5:4b` | local workflow path covered by safe proof | rerun in Phase 1.70 after tool-history bugfix | explicit live workflow dogfood target |
| Groq / `llama-3.3-70b-versatile` | schema export + loop implemented | env-gated | OpenAI-compatible path |
| Cerebras / `gpt-oss-120b` | schema export + loop implemented | env-gated | deprecated `llama3.1-8b` excluded from recommendation |
| Gemini / `gemini-2.5-flash-lite` | function-calling path implemented | env-gated | preferred Gemini tool path |
| Gemini / `gemini-2.0-flash-lite` | unsupported_tools | not attempted in live workflow path | function calling not supported |
| OpenRouter / `meta-llama/llama-3.2-3b-instruct:free` | schema export + loop implemented | env-gated | named free model |
| OpenRouter / `openrouter/free` | empty_output, not recommended | not required | excluded from tool recommendation |

## Current Phase 1.68 Status

- safe provider loop evidence: complete
- live provider evidence: not required for strict proof, env-gated when not explicitly enabled
- no API key values in logs, screenshots, or packaged review artifacts