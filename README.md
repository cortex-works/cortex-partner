cortex-partner

cortex-partner is a Rust-first MCP sidecar for coding assistants. It sits between a frontier coding agent (e.g. Claude Code, Cline, Roo Code) and a pool of cheaper or local LLM workers. The system owns routing, quota policy, durable SQLite memory, compact result handling, and minimal MCP tools while keeping models replaceable behind adapters.

Status: Phase 1.65 - Release UX Polish + Proof Gate Hardening. Local Alpha path. Prototype complete. Provider layer validated (Ollama, Groq, Gemini, Cerebras, OpenRouter). See `docs/phase1.65-release-polish.md`, `docs/partner-token-optimization.md`, and `docs/release-readiness-report.md`.

## Supported Providers

| Provider | Kind | Status |
|---|---|---|
| Ollama (Local) | Local | Validated (qwen3.5:4b) |
| Groq | Free Cloud | Validated |
| Google Gemini | Free Cloud | Validated via fallback |
| Cerebras | Free Cloud | Validated |
| OpenRouter | Free Cloud | Fallback only |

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
# strict proof runs clippy, browser acceptance, fresh screenshots, and review artifact packaging during the run
CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh

# regenerate fresh manifest-backed screenshots
CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh

# package the phase1.65 review artifact
PHASE_NAME=phase1.65 ./scripts/package-review-artifacts.sh

# create the clean source archive from HEAD
git archive --format=zip --output cortex-partner-phase1.65-release-polish.zip HEAD
```

- Screenshot manifest: `artifacts/ui-overview/screenshot-manifest.json`
- Review artifact: `cortex-partner-phase1.65-review-artifacts.zip`
- Source archive: `cortex-partner-phase1.65-release-polish.zip`
- Release readiness: **97%**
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

- Non-Ollama native loops are still pending
- Dashboard Execute Real remains unavailable
- Dynamic write tools remain disabled
- Live provider parity remains env-gated

## Philosophy

- Good enough for local use. Easy to install, run, and understand.
- Free/local providers first.
- Users who need enterprise behavior can fork and extend.
- Hybrid routing — off-load routine tasks to free/local models, reserve frontier models for complex reasoning.
- Asynchronous jobs with ID-based polling.
- Token optimisation through compression and structured packets.
