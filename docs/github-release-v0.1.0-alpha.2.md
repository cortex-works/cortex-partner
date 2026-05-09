# Cortex Partner v0.1.0-alpha.2 — Local Alpha Packaging Refresh

## Release Notes

- `v0.1.0-alpha.1` remains untouched on its original commit.
- `v0.1.0-alpha.2` packages current `HEAD` with refreshed release docs and regenerated source/review artifacts.
- The Phase 1.70 live provider truth table is unchanged from the latest verified proof set.

## What Works

- local dashboard with a safe demo flow
- dynamic read-only tools
- MCP exposure for 6 read-only tools
- Ollama `qwen3.5:4b` live native-loop success
- Groq `llama-3.3-70b-versatile` live native-loop success
- provider parity and recommendation classification from runtime helpers
- local data export, backup, reset, and status commands

## Known Limitations

- dashboard `Execute Real` remains unavailable
- write tools remain disabled
- `cerebras/gpt-oss-120b` is unavailable in the current live proof
- `gemini/gemini-2.5-flash-lite` is rate-limited in the current live proof
- `openrouter/meta-llama/llama-3.2-3b-instruct:free` is unavailable in the current live proof
- `openrouter/free` remains unstable and demoted for tool workflows
- `partner_workflow_proof` remains `PARTIAL`

## Install

```bash
cp .env.example .env
cargo build --release
./target/release/cortex dashboard serve
```

## Optional Dogfood Commands

```bash
PHASE_NAME=phase1.70 CORTEX_FINAL_RELEASE_STRICT=true RUST_TEST_THREADS=1 ./scripts/final-release-proof.sh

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

## Safety Notes

- API keys stay in env vars only and must not be included in reports or screenshots.
- Browser real execution remains unavailable by design.
- Dynamic tools remain read-only.
- Real provider calls remain env-gated.

## Attachments

- `cortex-partner-v0.1.0-alpha.2-source.zip`
- `cortex-partner-v0.1.0-alpha.2-review-artifacts.zip`