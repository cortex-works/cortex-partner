# Cortex Partner v0.1.0-alpha.2 Release Notes

## Summary

Cortex Partner `v0.1.0-alpha.2` is a local-first OSS alpha for running a safe local dashboard, a mock-first demo flow, and read-only LLM tool workflows without storing secrets or exposing write-capable execution.

`v0.1.0-alpha.1` remains untouched on its original commit. `v0.1.0-alpha.2` is the refreshed packaging tag built from current `HEAD` with the same Phase 1.70 live-provider truth table.

This is a local alpha pre-release, not a production claim.

## Proof Snapshot

- Rust verification: `563` tests passed
- Frontend verification: `100` tests passed in `npm run check`
- Playwright verification: `32` tests passed in `npm run e2e:v01`
- Strict proof: `21` passed, `0` failed, `0` skipped
- Token proof: `partner_workflow_proof = PARTIAL`, `tool_backed_large_proof = PASS`

## What Works

- Local dashboard with a safe demo flow and no browser `Execute Real` control
- Dynamic read-only tools in the CLI, dashboard views, and MCP sidecar
- MCP sidecar exposure for 6 read-only tools
- Local data export, backup, reset, and status commands
- Provider parity and recommendation reporting from runtime helpers
- Ollama `qwen3.5:4b` live native-tool success
- Groq `llama-3.3-70b-versatile` live native-tool success
- CLI real-provider execution when the explicit env gates are enabled

## Current Provider Status

| Provider | Current Release Status |
|---|---|
| Ollama / `qwen3.5:4b` | primary local provider, live success |
| Groq / `llama-3.3-70b-versatile` | healthy cloud fallback, live success |
| Cerebras / `gpt-oss-120b` | `model_not_found` in current live evidence |
| Gemini / `gemini-2.5-flash-lite` | `rate_limited` in current live evidence |
| OpenRouter / `meta-llama/llama-3.2-3b-instruct:free` | `model_not_found` in current live evidence |
| Gemini / `gemini-2.0-flash-lite` | `unsupported_tools` |
| OpenRouter / `openrouter/free` | unstable and demoted for tool workflows |

## Quick Start

```bash
git clone https://github.com/cortex-works/cortex-partner.git
cd cortex-partner
cp .env.example .env
cargo build --release
./target/release/cortex dashboard serve
```

Open `http://127.0.0.1:8787`.

## Optional Live Dogfood

```bash
CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true \
CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true \
CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/live-provider-dogfood.sh --json

CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true \
CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true \
CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/live-partner-workflow-dogfood.sh --json

CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true \
CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true \
CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/native-loop-live-proof.sh --json
```

## Safety Warnings

- Dashboard execution remains safe and mock-first; browser `Execute Real` is unavailable
- CLI real-provider execution is env-gated and outside the browser flow
- Dynamic tools remain read-only
- API keys stay in env vars only and are never stored in SQLite
- Exported archives exclude `.env`, raw prompts, and full raw outputs

## Known Limitations

- `cerebras/gpt-oss-120b` is unavailable in the current live evidence
- `gemini/gemini-2.5-flash-lite` is rate-limited in the current live evidence
- `openrouter/meta-llama/llama-3.2-3b-instruct:free` is unavailable in the current live evidence
- `openrouter/free` can answer in some runs but remains unstable and demoted
- `gemini/gemini-2.0-flash-lite` does not support the native read-only tool loop
- `partner_workflow_proof` remains `PARTIAL`
- Browser real execution remains unavailable
- Write tools remain disabled

## Release Artifacts

- Source archive: `cortex-partner-v0.1.0-alpha.2-source.zip`
- Review artifact: `cortex-partner-v0.1.0-alpha.2-review-artifacts.zip`

## Report Issues

- Do not include `.env`, API keys, or raw outputs in bug reports
- Include `cortex data status` output
- Include `cortex provider health` output
- Describe what you expected versus what happened
