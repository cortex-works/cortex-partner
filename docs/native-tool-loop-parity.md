# Native Tool Loop Parity

Phase 1.70 keeps the source-level provider loop support aligned with the live proof path, including the Ollama-specific tool history format required by `/api/chat`.

## Runtime Signals

Native loop parity is derived from runtime helpers instead of static tables:

- `cortex tools native-capabilities --json`
- `cortex partner provider-parity --json`
- `cortex partner provider-quality --json`

These reports confirm whether a provider/model pair can export tool schema, whether the live loop is implemented, and whether the model should be recommended for read-only workflow use.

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

## Current Safe Matrix

| Provider | Model | Loop | Recommendation |
|---|---|---|---|
| Ollama | `qwen3.5:4b` | implemented | best for local native tools |
| Groq | `llama-3.3-70b-versatile` | implemented | requires key for live use |
| Cerebras | `gpt-oss-120b` | implemented | requires key for live use |
| Gemini 2.5 | `gemini-2.5-flash-lite` | implemented | requires key for live use |
| Gemini 2.0 | `gemini-2.0-flash-lite` | unsupported | not recommended for tool workflows |
| OpenRouter named free | `meta-llama/llama-3.2-3b-instruct:free` | implemented | model-dependent, requires key |
| OpenRouter unstable free | `openrouter/free` | implemented | use a named model instead |

Dashboard dogfood status visibility is intentionally deferred; the UI already shows runtime parity, AUTO, and HYBRID data, but the phase log summaries remain artifact-driven for now.

Phase 1.70 bugfix note: the Ollama native loop now replays assistant/tool history using Ollama's own `tool_calls[].function.arguments` object shape plus `role=tool` and `tool_name`, instead of the OpenAI-style replay that caused the live `HTTP 400` failure after the first tool call.