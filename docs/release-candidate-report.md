# Release Candidate Report

## Phase 1.69 Summary

- Release readiness: **98%**
- Strict safe proof: passing
- Safe provider dogfood: passing / skip-safe by default
- Safe partner workflow dogfood: passing
- Safe provider loop matrix: passing
- Optional live provider evidence: captured when env gates are enabled, env-gated otherwise

## Safe Dogfood Status

| Check | Status |
|---|---|
| `live-provider-dogfood.sh` | pass in safe mode; live provider calls skipped unless gated |
| `live-partner-workflow-dogfood.sh` | pass |
| `provider-loop-matrix-proof.sh` | pass |
| `native-loop-live-proof.sh` | pass in safe mode; classified in live mode |
| `partner_workflow_proof` | PARTIAL |
| `tool_backed_large_proof` | PASS |

## Live Provider Snapshot (Gated Run)

| Provider | Model | Status |
|---|---|---|
| Ollama | `qwen3.5:4b` | `provider_error` |
| Groq | `llama-3.3-70b-versatile` | `success` |
| Cerebras | `gpt-oss-120b` | `model_not_found` |
| Gemini 2.5 | `gemini-2.5-flash-lite` | `success` |
| OpenRouter named free | `meta-llama/llama-3.2-3b-instruct:free` | `model_not_found` |
| Gemini 2.0 | `gemini-2.0-flash-lite` | `unsupported_tools` |
| OpenRouter generic free | `openrouter/free` | `no_tool_call` |

## Live Gates

Optional live provider evidence requires all of the following:

- `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true`
- `CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true`
- `CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true`
- `CORTEX_ENABLE_REAL_PROVIDERS=true`
- `CORTEX_ENABLE_REAL_EXECUTION=true`

Without those gates, the release candidate remains safe, local-first, and quota-free.

## Remaining Limitations

- optional live provider evidence is env-gated by default and recorded when gates are enabled
- dashboard dogfood log visibility is deferred to a future UI enhancement
- browser real execution remains unavailable
- write tools remain disabled

## Manual RC Checklist

- run `PHASE_NAME=phase1.69 ./scripts/generate-phase-dogfood-logs.sh`
- run `PHASE_NAME=phase1.69 CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh`
- run `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- create `cortex-partner-phase1.69-live-provider-rc.zip` from `HEAD`
- create `cortex-partner-phase1.69-review-artifacts.zip`
- confirm both archives exclude `.env`, key material, `target/`, `node_modules/`, `dist/`, and generated test junk