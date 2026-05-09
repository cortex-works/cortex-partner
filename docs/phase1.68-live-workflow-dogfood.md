# Phase 1.68 Live Workflow Dogfood

Phase 1.68 closes the remaining release-candidate proof gaps after artifact correction.

## Scope

- add a safe `live-partner-workflow-dogfood.sh` path that never makes cloud calls by default
- add `provider-loop-matrix-proof.sh` for runtime-derived native loop parity
- keep real provider calls env-gated
- keep dynamic tools read-only
- keep browser real execution unavailable

## Safe Proof Outputs

The Phase 1.68 review package must be built from fresh outputs at current `HEAD`:

- `artifacts/logs/phase1.68-safe-dogfood.log`
- `artifacts/logs/phase1.68-safe-dogfood.json`
- `artifacts/logs/phase1.68-partner-workflow-dogfood.json`
- `artifacts/logs/phase1.68-provider-loop-matrix.json`
- `artifacts/logs/phase1.68-live-dogfood.json`

## Live Gates

Live provider calls remain optional and only run when all gates are enabled:

- `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true`
- `CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true`
- `CORTEX_ENABLE_REAL_PROVIDERS=true`
- `CORTEX_ENABLE_REAL_EXECUTION=true`

Without those gates, the release proof records live dogfood as `not_run` or `env-gated` instead of pretending it succeeded.

## Expected Provider Outcomes

- Ollama: live native loop supported when the local model is installed
- Groq: live native loop available when the API key and provider model are available
- Cerebras: live native loop available when the API key and provider model are available
- Gemini 2.5: live function-calling path available when the API key is available
- OpenRouter named free model: model-dependent live loop path
- Gemini 2.0 Flash Lite: unsupported for tool workflows by design