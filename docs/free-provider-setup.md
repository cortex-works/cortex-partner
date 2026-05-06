# Free LLM Provider Setup Guide

## Overview

cortex-partner Phase 1.35 adds free-first LLM provider integration. You can configure free API keys from four providers, verify provider health via safe minimal probes, and view provider status in CLI and dashboard.

## Supported Free Providers

| Provider | Provider ID | Kind | Env Var | Signup |
|---|---|---|---|---|
| Groq | `groq` | OpenAI-compatible | `GROQ_API_KEY` | https://console.groq.com |
| Google Gemini | `gemini` | Gemini native | `GEMINI_API_KEY` | https://aistudio.google.com/apikey |
| Cerebras | `cerebras` | OpenAI-compatible | `CEREBRAS_API_KEY` | https://cerebras.ai |
| OpenRouter | `openrouter` | OpenAI-compatible | `OPENROUTER_API_KEY` | https://openrouter.ai |

## Setup

```bash
# Set your API keys (get them from each provider's website)
export GROQ_API_KEY="..."
export GEMINI_API_KEY="..."
export CEREBRAS_API_KEY="..."
export OPENROUTER_API_KEY="..."

# Enable real provider calls (required for probes and live execution)
export CORTEX_ENABLE_REAL_PROVIDERS=true
```

## Check Status

```bash
# List free providers and their status
cortex provider free-list

# Full diagnostic check
cortex provider free-doctor

# List all providers (including local)
cortex provider list
```

## Safe Probe

```bash
# Probe a provider with a minimal safe prompt ("Reply with exactly: OK")
cortex provider probe --provider groq
cortex provider probe --provider gemini
cortex provider probe --provider cerebras
cortex provider probe --provider openrouter

# Probe with a specific model
cortex provider probe --provider groq --model llama-3.1-8b-instant

# View recent probe history
cortex provider probe-history
cortex provider probe-history --provider groq
```

## Free Tier Caveats

- **Groq**: Free tier has rate limits (30 RPM, 6000 TPM). API is fast.
- **Gemini**: Free API key from Google AI Studio. Rate limits apply at Google project level.
- **Cerebras**: Token-bucket rate limits. Free tier subject to change.
- **OpenRouter**: Unfunded = 50 req/day, 20 RPM. Very limited but accesses many models through one API key.

## Important

- API keys are read from environment variables only. Never stored in SQLite.
- The dashboard does not store or display API key values.
- No real provider execution occurs by default. CORTEX_ENABLE_REAL_PROVIDERS must be set.
- Provider probe is a minimal safe check, not full partner execution.
- Dashboard execution remains mock-only in this phase.
- Gemini uses only GEMINI_API_KEY in request code. No project name/number required.

## Postponed Providers

These providers are not implemented in this phase:
- Cloudflare Workers AI (different API shape)
- Hugging Face Inference Providers (tiny free credits)
- Mistral (free tier exists but less central)
- Together AI (generally requires credit purchase)

## Security

If API keys were exposed in screenshot/chat/logs, rotate them immediately on each provider's console.
