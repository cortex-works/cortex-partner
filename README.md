cortex-partner

cortex-partner is a Rust-first MCP sidecar for coding assistants. It sits between a frontier coding agent (e.g. Claude Code, Cline, Roo Code) and a pool of cheaper or local LLM workers. The system owns routing, quota policy, durable SQLite memory, compact result handling, and minimal MCP tools while keeping models replaceable behind adapters.

Status: Phase 1.70 - Live Provider Bugfix Closure + Final Release Candidate. Safe proof remains local-first, and live provider evidence is now captured as classified phase logs when the env gates are enabled. See `docs/phase1.70-live-provider-bugfix-closure.md`, `docs/provider-live-parity.md`, `docs/release-candidate-report.md`, and `docs/release-readiness-report.md`.

## Supported Providers

| Provider | Kind | Status |
|---|---|---|
| Ollama (Local) | Local | `qwen3.5:4b` is the current primary local model |
| Groq | Free Cloud | OpenAI-compatible loop implemented, current healthy cloud fallback |
| Google Gemini | Free Cloud | Gemini 2.5 implemented, Gemini 2.0 unsupported, latest live proof may rate limit |
| Cerebras | Free Cloud | OpenAI-compatible loop implemented, `gpt-oss-120b` currently unavailable in live proof |
| OpenRouter | Free Cloud | `openrouter/free` demoted; named free model currently requires manual selection |

## Quick Start

```bash
# Build
cargo build --release

# Start dashboard
./target/release/cortex dashboard serve --host 127.0.0.1 --port 8787

# Check providers
./target/release/cortex provider free-doctor

# Run real execution (requires env gates)
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
./target/release/cortex exec real --text "Say OK" --provider ollama --model qwen3.5:4b
```

## Architecture

```
cortex-core/      — Domain types, registry, limits, routing, contracts
cortex-storage/   — SQLite WAL persistence
cortex-adapters/  — ModelAdapter trait + OpenAI, Ollama, Gemini, Mock adapters
cortex-cli/       — CLI and dashboard API
cortex-mcp/       — MCP JSON-RPC stdio server
apps/web/         — Browser dashboard (Vite + TypeScript)
```

## Proof and Artifacts

```bash
# strict proof runs clippy, safe workflow dogfood, provider loop matrix checks,
# fresh log generation, fresh screenshots, and review artifact packaging
PHASE_NAME=phase1.70 CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh

# regenerate the phase dogfood log bundle from current HEAD
PHASE_NAME=phase1.70 ./scripts/generate-phase-dogfood-logs.sh

# safe/default dogfood commands (no cloud calls)
./scripts/live-provider-dogfood.sh
./scripts/live-partner-workflow-dogfood.sh
./scripts/native-loop-live-proof.sh
./scripts/provider-loop-matrix-proof.sh

# regenerate fresh manifest-backed screenshots
CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh

# package the phase1.70 review artifact
PHASE_NAME=phase1.70 ./scripts/package-review-artifacts.sh

# create the clean source archive from HEAD
git archive --format=zip --output cortex-partner-phase1.70-live-provider-bugfix-rc.zip HEAD

# optional live dogfood (env-gated)
CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true \
CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true \
CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/live-provider-dogfood.sh --json
```

- Screenshot manifest: `artifacts/ui-overview/screenshot-manifest.json`
- Review artifact: `cortex-partner-phase1.70-review-artifacts.zip`
- Source archive: `cortex-partner-phase1.70-live-provider-bugfix-rc.zip`
- Release readiness: see `docs/release-readiness-report.md`
- Safe dogfood: `live-provider-dogfood=SKIP/PASS`, `live-partner-workflow-dogfood=PASS`, `native-loop-live-proof=not_run`, `provider-loop-matrix-proof=PASS`
- Live dogfood: current Phase 1.70 evidence is classified, not binary; unavailable and rate-limited models are downgraded instead of hidden
- Partner workflow token proof: `PARTIAL` with supporting `tool_backed_large_proof: PASS`

## v0.1 Roadmap (≤4 sessions remaining)

1. Browser local UX final
2. OSS install + config final
3. Local data export / reset / backup
4. v0.1 Local Alpha release prep

## Out of Scope / Deferred

- LanceDB semantic memory
- LLM-as-judge
- Desktop/Tauri (frozen, experimental code retained for reference)
- CI/CD / GitHub Actions
- Playwright / browser automation
- Cloud deployment / SaaS
- Enterprise auth / multi-user
- Write tools / autonomous execution
- Advanced circuit breaker / cost accounting
- Additional provider integrations
- Paid-first providers

## Security

- API keys from env vars only, never stored
- No raw prompts/outputs in database (hashes and capped previews)
- Dashboard real execution behind triple env gate + typed confirmation
- Local binding enforced by default
- MCP tools are read-only (6 tools)

## Current Limitations

- Live provider calls remain env-gated, but runtime recommendations now reflect the latest classified live evidence when present
- Dashboard Execute Real remains unavailable
- Dashboard does not yet surface phase dogfood log summaries; parity remains visible through existing runtime panels
- Dynamic write tools remain disabled
- Browser real execution remains unavailable

## Philosophy

- Good enough for local use. Easy to install, run, and understand.
- Free/local providers first.
- Users who need enterprise behavior can fork and extend.
- Hybrid routing — off-load routine tasks to free/local models, reserve frontier models for complex reasoning.
- Asynchronous jobs with ID-based polling.
- Token optimisation through compression and structured packets.
