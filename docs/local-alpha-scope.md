# Cortex Partner v0.1 Local Alpha — Scope

## Target

Cortex Partner v0.1 Local Alpha — a hobby open-source local-first LLM routing sidecar.

## In Scope for v0.1

| Component | Purpose |
|---|---|
| **Local browser dashboard** | `cortex dashboard serve` at localhost |
| **SQLite local storage** | All state durable, no cloud dependency |
| **Ollama local provider** | `qwen3.5:4b` validated, zero API key |
| **Free cloud providers** | Groq, Gemini, Cerebras, OpenRouter — setup, probe, health |
| **Provider health/recommend** | `cortex provider health` / `recommend` |
| **CLI real execution** | `cortex exec real` — gated behind env vars |
| **Dashboard alpha demo flow** | Run Safe Demo, mock execution, report export |
| **Execution/probe history** | Persisted, viewable via CLI and dashboard |
| **Simple export/report** | Markdown and JSON via `cortex exec report` |
| **.env-based keys** | API keys from environment only, never stored |
| **Local-first security** | No secrets in DB, no raw prompts/outputs, capped previews |

## Out of Scope (deferred, frozen, or not planned)

| Area | Status |
|---|---|
| Enterprise security / multi-user auth | Not planned |
| Cloud hosting / SaaS deployment | Not planned |
| CI/CD / GitHub Actions | Not planned |
| Desktop/Tauri app | Frozen — existing code preserved for reference |
| Playwright / browser automation testing | Not planned |
| LanceDB semantic memory | Deferred — could be added later |
| LLM-as-judge | Not planned |
| Write tools / autonomous execution | Not planned |
| Advanced circuit breaker | Not planned |
| Complex cost accounting | Not planned |
| Production monitoring / telemetry | Not planned |
| Additional provider integrations | Not planned |
| Paid-first providers | Not planned |

## Remaining Work (≤4 sessions)

1. Browser local UX final
2. OSS install + config final
3. Local data export / reset / backup minimal
4. v0.1 Local Alpha release prep

## Guiding Principles

- Good enough for local use.
- Easy to install. Easy to run. Easy to understand.
- Free/local providers first.
- Users who need enterprise behavior can fork and extend.
