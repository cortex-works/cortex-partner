# Native Tool Loop Parity

Phase 1.68 closes the gap between source-level provider loop support and proof-level evidence.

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