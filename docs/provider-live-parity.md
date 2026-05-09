# Provider Live Parity

Phase 1.69 tracks provider-by-provider native tool loop evidence separately from static parity and includes live classified outcomes.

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
| Ollama / `qwen3.5:4b` | local workflow path covered by safe proof | local-only, requires installed model | explicit live workflow dogfood target |
| Groq / `llama-3.3-70b-versatile` | schema export + loop implemented | env-gated | OpenAI-compatible path |
| Cerebras / `gpt-oss-120b` | schema export + loop implemented | env-gated | deprecated `llama3.1-8b` excluded from recommendation |
| Gemini / `gemini-2.5-flash-lite` | function-calling path implemented | env-gated | preferred Gemini tool path |
| Gemini / `gemini-2.0-flash-lite` | unsupported_tools | not attempted in live workflow path | function calling not supported |
| OpenRouter / `meta-llama/llama-3.2-3b-instruct:free` | schema export + loop implemented | env-gated | named free model |
| OpenRouter / `openrouter/free` | empty_output, not recommended | not required | excluded from tool recommendation |

## Current Phase 1.69 Status

- safe provider loop evidence: complete
- live provider evidence: captured with env gates and classified per provider/model
- no API key values in logs, screenshots, or packaged review artifacts

## Latest Live Classification Snapshot

| Provider | Model | Live Status | Notes |
|---|---|---|---|
| Ollama | `qwen3.5:4b` | `provider_error` | local native loop reached tool call, final answer format still inconsistent |
| Groq | `llama-3.3-70b-versatile` | `success` | native loop + tool call successful |
| Cerebras | `gpt-oss-120b` | `model_not_found` | provider returned HTTP 404 model access/availability error |
| Gemini 2.5 | `gemini-2.5-flash-lite` | `success` | native loop + tool call successful |
| OpenRouter named free | `meta-llama/llama-3.2-3b-instruct:free` | `model_not_found` | no compatible endpoint found for this model on current account |
| Gemini 2.0 | `gemini-2.0-flash-lite` | `unsupported_tools` | function calling unsupported by model |
| OpenRouter generic free | `openrouter/free` | `no_tool_call` | final answer returned without tool execution; remains demoted |