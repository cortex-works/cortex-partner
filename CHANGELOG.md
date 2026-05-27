# Changelog

## v0.1.0-alpha.3 (published pre-release)

Published the GitHub pre-release for the current local alpha milestone.

### Verified
- Annotated tag `v0.1.0-alpha.3` points to `04362ba553f18f1e6b0c092476ba85b55c554a4c`
- Published assets are `cortex-partner-v0.1.0-alpha.3-source.zip`, `cortex-partner-phase1.70-review-artifacts.zip`, and `cortex-partner-code-review-04362ba.zip`
- `./scripts/verify-published-release.sh --json` returns `status=pass`

### Current Guides
- Repository returned to normal development mode after publish
- Current user setup and operating guidance now lives in `docs/install.md`, `docs/configuration.md`, and `docs/troubleshooting.md`

## v0.1.0-alpha.2 (packaging refresh)

Refresh the local alpha release packaging from current `HEAD` without moving the existing `v0.1.0-alpha.1` tag.

### Verified
- Release proof passed with `563` Rust tests, `100` frontend tests, `32` Playwright tests, and `21` strict proof checks
- Source archive and review artifact were regenerated from current `HEAD` for alpha.2 packaging
- `v0.1.0-alpha.1` remains untouched while `v0.1.0-alpha.2` carries the refreshed release draft and artifact names

## v0.1.0-alpha.1 (initial local alpha)

First source release of Cortex Partner as a hobby OSS local alpha.

### Added
- Browser local dashboard with safe demo flow
- Provider setup for Ollama, Groq, Gemini, Cerebras, OpenRouter
- Provider probe, health check, and recommendation CLI
- CLI real execution with safety gates
- Circuit breaker for provider reliability
- Local data management: export, backup, reset
- MCP sidecar with 6 read-only tools
- Alpha report generation (markdown + JSON)
- SQLite local persistence for all data
- Configuration via environment variables

### Verified
- Release proof passed with `563` Rust tests, `100` frontend tests, `32` Playwright tests, and `21` strict proof checks
- Dashboard execution remains safe and mock-first; browser `Execute Real` is unavailable
- CLI real-provider execution remains env-gated
- Dynamic tools remain read-only
- Ollama `qwen3.5:4b` and Groq `llama-3.3-70b-versatile` both passed the current live native-loop proof

### Current limitations
- `cerebras/gpt-oss-120b` is `model_not_found` in the latest live evidence
- `gemini/gemini-2.5-flash-lite` is `rate_limited` in the latest live evidence
- `openrouter/meta-llama/llama-3.2-3b-instruct:free` is `model_not_found` in the latest live evidence
- `openrouter/free` remains unstable and demoted for tool workflows
- `gemini-2.0-flash-lite` remains `unsupported_tools`
- `partner_workflow_proof` remains `PARTIAL`

### Deferred
- LanceDB semantic memory (future)
- Desktop/Tauri app (frozen)
- CI/CD / GitHub Actions
- Write tools / autonomous execution
- Cloud deployment / SaaS
