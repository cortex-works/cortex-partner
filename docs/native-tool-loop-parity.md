# Native Tool Loop Parity

Phase 1.70 keeps the source-level provider loop support aligned with the live proof path for the `v0.1.0-alpha.2` local alpha release, including the Ollama-specific tool history format required by `/api/chat`.

## Runtime Signals

Native loop parity is derived from runtime helpers instead of static tables:

- `cortex tools native-capabilities --json`
- `cortex partner provider-parity --json`
- `cortex partner provider-quality --json`
- `cortex partner route --workflow repo_summary --json`

These reports confirm whether a provider/model pair can export tool schema, whether the live loop is implemented, whether the model should be recommended for read-only workflow use, and whether the workflow's compact context budget fits the selected AUTO/HYBRID path.

## Expected Parity

- Ollama: implemented
- Groq: implemented via OpenAI-compatible loop
- Cerebras: implemented via OpenAI-compatible loop
- Gemini 2.5: implemented via Gemini function-calling loop
- Gemini 2.0 Flash Lite: unsupported
- OpenRouter named free model: implemented, model-dependent quality

## Proof Surface

`scripts/provider-loop-matrix-proof.sh` is the phase proof script for this matrix.

- Safe mode verifies parity from runtime reports only
- Live mode is env-gated and reuses the live workflow dogfood classification path
- Secret patterns and key-like material are treated as proof failures

Normal development can use `./scripts/partner-context-budget-proof.sh` for the coding-sidecar surface. It validates all ten deterministic workflow plans, compact budget packs, budget-aware routes, and one MCP compact `tools/call` without live provider calls.

## Current Phase 1.70 Matrix

| Provider | Model | Loop | Live Status | Recommendation |
|---|---|---|---|---|
| Ollama | `qwen3.5:4b` | implemented | `success` | best for local native tools |
| Groq | `llama-3.3-70b-versatile` | implemented | `success` | healthy cloud fallback |
| Cerebras | `gpt-oss-120b` | implemented | `model_not_found` | configured model unavailable; requires model update |
| Gemini 2.5 | `gemini-2.5-flash-lite` | implemented | `rate_limited` | use when quota is available |
| Gemini 2.0 | `gemini-2.0-flash-lite` | unsupported | `unsupported_tools` | not recommended for tool workflows |
| OpenRouter named free | `meta-llama/llama-3.2-3b-instruct:free` | implemented | `model_not_found` | manual model selection required |
| OpenRouter unstable free | `openrouter/free` | implemented | `success` | use a named model instead; still unstable and demoted |

Dashboard dogfood status visibility is intentionally deferred; the UI already shows runtime parity, AUTO, and HYBRID data, but the phase log summaries remain artifact-driven for now.

Phase 1.70 bugfix note: the Ollama native loop now replays assistant/tool history using Ollama's own `tool_calls[].function.arguments` object shape plus `role=tool` and `tool_name`, instead of the OpenAI-style replay that caused the live `HTTP 400` failure after the first tool call.