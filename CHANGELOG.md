# Changelog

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
