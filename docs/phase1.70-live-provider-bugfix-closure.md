# Phase 1.70 Live Provider Bugfix Closure

Phase 1.70 closes the remaining release-candidate gaps around real provider truthfulness, stale phase evidence packaging, and the Ollama qwen native tool loop.

## Scope

- fix the Ollama `qwen3.5:4b` native tool loop replay bug for real `/api/chat` tool history
- keep Groq as the healthy cloud success path
- classify Cerebras and OpenRouter named free failures as `model_not_found` instead of generic provider errors
- keep Gemini 2.5 truthful as `rate_limited` when the latest live proof hits quota
- generate only current-phase logs and package only the explicit Phase 1.70 log set
- keep safe proof local-first and env-gated for live calls

## Phase Outputs

The Phase 1.70 review package is built from these current-phase files:

- `artifacts/logs/phase1.70-safe-dogfood.log`
- `artifacts/logs/phase1.70-safe-dogfood.json`
- `artifacts/logs/phase1.70-partner-workflow-dogfood.json`
- `artifacts/logs/phase1.70-provider-loop-matrix.json`
- `artifacts/logs/phase1.70-live-provider-dogfood.json`
- `artifacts/logs/phase1.70-live-partner-workflow-dogfood.json`
- `artifacts/logs/phase1.70-native-loop-live-proof.json`

## Safe Status

- `live-provider-dogfood`: safe skip by default, no cloud call required
- `live-partner-workflow-dogfood`: pass in safe mode
- `native-loop-live-proof`: env-gated and explicit `not_run` in safe mode
- `provider-loop-matrix-proof`: pass in safe mode
- `partner_workflow_proof`: PARTIAL
- `tool_backed_large_proof`: PASS

## Live Provider Summary

| Provider | Model | Live Status | Notes |
|---|---|---|---|
| Ollama | `qwen3.5:4b` | `success` | native tool loop fixed and rerun live |
| Groq | `llama-3.3-70b-versatile` | `success` | current healthy cloud path |
| Cerebras | `gpt-oss-120b` | `model_not_found` | configured model unavailable |
| Gemini 2.5 | `gemini-2.5-flash-lite` | `rate_limited` | latest live proof hit quota |
| OpenRouter named free | `meta-llama/llama-3.2-3b-instruct:free` | `model_not_found` | manual model selection still required |
| Gemini 2.0 | `gemini-2.0-flash-lite` | `unsupported_tools` | function calling not supported |
| OpenRouter unstable free | `openrouter/free` | `success` | still demoted because the generic free route remains unstable |

## Safe and Live Gates

Safe proof remains local-first. Live provider runs only happen when the matching env gates are enabled:

- `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true`
- `CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true`
- `CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true`
- `CORTEX_ENABLE_REAL_PROVIDERS=true`
- `CORTEX_ENABLE_REAL_EXECUTION=true`

When those gates are absent, the live JSON files record `status: not_run` and `reason: env-gated` instead of pretending the live checks passed.