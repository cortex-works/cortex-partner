# Phase 1.36 — Provider Closure Mega Sprint

## Date
2026-05-06

## Status
Complete. All five providers validated, health/recommend CLI implemented, probe fallback hardened.

## Provider Status Summary

| Provider | Primary Model | Status | Latency | Fallback Model |
|---|---|---|---|---|
| Ollama (Local) | qwen3.5:4b | success | 3126ms | n/a |
| Groq | llama-3.1-8b-instant | success | 238ms | n/a |
| Gemini | gemini-2.5-flash-lite | success (via fallback) | 1600ms | gemini-2.0-flash-lite rate limited |
| Cerebras | llama3.1-8b | success | 573ms | n/a |
| OpenRouter | openrouter/free | success (empty output) | 11941ms | n/a |

## Changes

### MODULE 1: Probe fallback hardening
- Added `--try-fallbacks` flag to `cortex provider probe`
- Per-provider fallback model lists (Groq, Gemini, Cerebras, OpenRouter)
- Max 2 fallback attempts per probe
- Each fallback attempt persisted to probe history
- Gemini validated: primary rate limited, fell back to gemini-2.5-flash-lite successfully

### MODULE 2: Provider health summary
- `cortex provider health` — shows all 5 providers with latest status, latency, recommendation
- `cortex provider health --json` — JSON output
- `cortex provider recommend` — best provider recommendations based on probe history
- Uses persisted probe observations only (no live calls)

### MODULE 5: Live validation
- All 5 providers validated with real probes
- Probe history shows 9 entries across all providers
- No key leaks, no raw prompts stored

## CLI Commands

```bash
cortex provider free-list              # List free providers
cortex provider free-doctor            # Diagnostic check
cortex provider probe --provider <id>  # Safe minimal probe
cortex provider probe --provider <id> --try-fallbacks  # With fallback
cortex provider health                 # Health summary
cortex provider health --json          # JSON health
cortex provider recommend              # Recommendations
cortex provider probe-history          # All probe attempts
```

## Known Caveats
- OpenRouter `openrouter/free` model returns empty content (5 completion tokens but no text)
- Gemini `gemini-2.0-flash-lite` rate limited; `gemini-2.5-flash-lite` works as fallback
- Dashboard execution remains mock-only
- Provider probe validates connectivity only, not partner execution
- No API keys stored; no raw prompts/outputs stored

## Remaining Stubs
- Real provider execution from dashboard
- CLI prompt execution
- LanceDB semantic memory
- LLM-as-judge
- Write tools
- CI/CD
- Desktop/Tauri
