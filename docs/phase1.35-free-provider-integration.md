# Phase 1.35 — Free LLM Provider Integration + Live Probe MVP

## Date
2026-05-06

## Status
Complete. Five providers configured, four adapters work, CLI probe commands implemented.

## Implemented Providers

| Provider | Kind | Adapter | Status |
|---|---|---|---|
| Groq | OpenAI-compatible | OpenAICompatibleAdapter | Ready |
| Gemini | Gemini native | GeminiAdapter | Ready |
| Cerebras | OpenAI-compatible | OpenAICompatibleAdapter | Ready |
| OpenRouter | OpenAI-compatible | OpenAICompatibleAdapter | Ready |
| Ollama (Local) | Local Ollama | Existing OllamaAdapter | Unchanged |

## Changes

### MODULE 1: Provider config model
- Added `Gemini` variant to `ProviderKind`
- Added fields to `ProviderConfig`: `free_first`, `requires_api_key`, `safe_for_alpha_probe`, `probe_model`
- Renamed providers: `groq_free` → `groq`, `cerebras_free` → `cerebras`, `openrouter_free` → `openrouter`
- Added `gemini` provider with 4 models
- Updated `config/default-providers.json`

### MODULE 2: Gemini native adapter
- Implemented `GeminiAdapter` in `cortex-adapters/src/gemini.rs`
- Uses `x-goog-api-key` auth header
- POST to `models/{model}:generateContent`
- Handles auth errors, rate limits, empty candidates, missing text
- 10 unit tests for parsing, error classification, URL construction

### MODULE 3: OpenAI-compatible hardening
- Added 402 (Payment Required) billing error handling for OpenRouter
- Added test for the 402 path

### MODULE 4: Adapter registry + policy
- Wired `Gemini` into `AdapterFactory::build_gemini`
- Policy-gated: no live adapters without `CORTEX_ENABLE_REAL_PROVIDERS=true`
- `GeminiAdapter::new_with_key` made public

### MODULE 5: Provider probe CLI
- `cortex provider free-list` — shows free providers with env/status
- `cortex provider free-doctor` — diagnostic + setup guidance
- `cortex provider probe --provider <id>` — minimal safe probe
- `cortex provider probe-history` — recent probe results

### MODULE 6: Probe observation storage
- SQLite table `provider_probe_observations`
- CRUD: insert, list by provider, latest by provider
- `ProviderProbeRow` struct

### MODULE 7-8: Dashboard + smoke
- Existing dashboard provider panel shows renamed providers
- Smoke script: `scripts/free-provider-probe-smoke.sh`

### MODULE 9: Docs
- `docs/free-provider-setup.md` — setup guide for all four providers
- `docs/phase1.35-free-provider-integration.md` — this file

## Postponed
- Cloudflare Workers AI
- Hugging Face
- Mistral
- Together AI

## Env Vars
```
GROQ_API_KEY
GEMINI_API_KEY
CEREBRAS_API_KEY
OPENROUTER_API_KEY
CORTEX_ENABLE_REAL_PROVIDERS=true
```

## Remaining Stubs
- Real provider execution from dashboard
- CLI prompt execution
- LanceDB semantic memory
- LLM-as-judge
- Write tools
- CI/CD
- Desktop/Tauri
