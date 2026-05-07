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

### Deferred
- LanceDB semantic memory (future)
- Desktop/Tauri app (frozen)
- CI/CD / GitHub Actions
- Write tools / autonomous execution
- Cloud deployment / SaaS
