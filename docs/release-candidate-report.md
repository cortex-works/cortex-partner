# Release Candidate Report

## Phase 1.70 Summary

- Release mode: Final release candidate
- Strict safe proof: phase-aware and safe-env scoped
- Safe provider dogfood: passing / skip-safe by default
- Safe partner workflow dogfood: passing
- Safe native loop proof: explicit `not_run` in safe mode
- Safe provider loop matrix: passing
- Live provider evidence: classified when env gates are explicitly enabled

## Safe Dogfood Status

| Check | Status |
|---|---|
| `live-provider-dogfood.sh` | pass in safe mode; live provider calls skipped unless gated |
| `live-partner-workflow-dogfood.sh` | pass |
| `native-loop-live-proof.sh` | env-gated `not_run` in safe mode; classified in live mode |
| `provider-loop-matrix-proof.sh` | pass |
| `partner_workflow_proof` | PARTIAL |
| `tool_backed_large_proof` | PASS |

## Live Gates

Optional live provider evidence requires all of the following:

- `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true`
- `CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true`
- `CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true`
- `CORTEX_ENABLE_REAL_PROVIDERS=true`
- `CORTEX_ENABLE_REAL_EXECUTION=true`

Without those gates, the release candidate remains safe, local-first, and quota-free.

## Current Live Outcomes

- `ollama/qwen3.5:4b`: `success`
- `groq/llama-3.3-70b-versatile`: `success`
- `cerebras/gpt-oss-120b`: `model_not_found`
- `gemini/gemini-2.5-flash-lite`: `rate_limited`
- `openrouter/meta-llama/llama-3.2-3b-instruct:free`: `model_not_found`
- `gemini/gemini-2.0-flash-lite`: `unsupported_tools`
- `openrouter/free`: returns a final answer but remains demoted for tool workflows

## Remaining Limitations

- optional live provider evidence is still outside the safe proof path
- dashboard dogfood log visibility is deferred to a future UI enhancement
- browser real execution remains unavailable
- write tools remain disabled

## Manual RC Checklist

- run `PHASE_NAME=phase1.70 ./scripts/generate-phase-dogfood-logs.sh`
- run `PHASE_NAME=phase1.70 CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh`
- run `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- create `cortex-partner-phase1.70-live-provider-bugfix-rc.zip` from `HEAD`
- create `cortex-partner-phase1.70-review-artifacts.zip`
- confirm both archives exclude `.env`, key material, `target/`, `node_modules/`, `dist/`, and generated test junk