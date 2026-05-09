# Native Tool Loop Parity

Phase 1.69 closes the gap between source-level provider loop support and proof-level evidence by adding dedicated native-loop live proof logging.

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

`scripts/provider-loop-matrix-proof.sh` and `scripts/native-loop-live-proof.sh` are the phase proof scripts for this matrix.

- Safe mode verifies parity from runtime reports only
- Live mode is env-gated and reuses the live workflow dogfood classification path
- Secret patterns and key-like material are treated as proof failures

`scripts/native-loop-live-proof.sh` outputs provider-by-provider rows with:

- `provider`
- `model`
- `schema_export`
- `loop_status`
- `live_status`
- `recommendation`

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