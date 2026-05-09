# Phase 1.69 Live Provider RC

## Scope

Phase 1.69 closes the remaining release-candidate gap by capturing live provider execution evidence while keeping strict proof safe-by-default.

## Ollama Model Consistency

- Local recommendation/default model is normalized to `qwen3.5:4b`.
- `llama3.2` remains supported as a fallback local model.
- Safe AUTO/HYBRID/workflow dogfood now consistently selects `ollama/qwen3.5:4b`.

## Required Safe Proof Outputs

Phase log generation for `PHASE_NAME=phase1.69` writes:

- `artifacts/logs/phase1.69-safe-dogfood.log`
- `artifacts/logs/phase1.69-safe-dogfood.json`
- `artifacts/logs/phase1.69-partner-workflow-dogfood.json`
- `artifacts/logs/phase1.69-provider-loop-matrix.json`
- `artifacts/logs/phase1.69-live-provider-dogfood.json`
- `artifacts/logs/phase1.69-live-partner-workflow-dogfood.json`
- `artifacts/logs/phase1.69-native-loop-live-proof.json`

When live gates are off, live JSON files are explicit `not_run` / `env-gated` payloads.

## Live Gates

Live provider execution runs only when explicit gates are enabled:

- `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true`
- `CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true`
- `CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true`
- `CORTEX_ENABLE_REAL_PROVIDERS=true`
- `CORTEX_ENABLE_REAL_EXECUTION=true`

## Live Provider Classification Snapshot

| Provider | Model | Classification |
|---|---|---|
| Ollama | `qwen3.5:4b` | `provider_error` |
| Groq | `llama-3.3-70b-versatile` | `success` |
| Cerebras | `gpt-oss-120b` | `model_not_found` |
| Gemini 2.5 | `gemini-2.5-flash-lite` | `success` |
| OpenRouter named free | `meta-llama/llama-3.2-3b-instruct:free` | `model_not_found` |
| Gemini 2.0 | `gemini-2.0-flash-lite` | `unsupported_tools` |
| OpenRouter generic free | `openrouter/free` | `no_tool_call` |

## Native Loop Live Proof

`scripts/native-loop-live-proof.sh` provides provider-by-provider native loop evidence with:

- `provider`
- `model`
- `schema_export`
- `loop_status`
- `live_status`
- `recommendation`

## Token Optimization Truth

- `partner_workflow_proof: PARTIAL`
- `tool_backed_large_proof: PASS`

The partner-workflow benchmark still includes orchestration overhead, so the release claim remains explicit `PARTIAL` instead of claiming threshold pass.
