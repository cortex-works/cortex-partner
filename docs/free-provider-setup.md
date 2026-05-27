# Provider Setup Guide

This guide covers the supported local and free/cloud provider paths for Cortex Partner.

## Supported Providers

| Provider | Provider ID | Notes |
|---|---|---|
| Ollama local | `ollama_local` | Default local path using `qwen3.5:4b` |
| Groq | `groq` | Fast free cloud path via `GROQ_API_KEY` |
| Gemini | `gemini` | Free cloud path via `GEMINI_API_KEY` |
| Cerebras | `cerebras` | Free cloud path via `CEREBRAS_API_KEY` |
| OpenRouter | `openrouter` | Free cloud path via `OPENROUTER_API_KEY` |

## Local Ollama Path

```bash
ollama serve
ollama pull qwen3.5:4b

target/debug/cortex provider probe --provider ollama_local
```

## Cloud Provider Path

Set the keys you want in `.env` or export them in your shell:

```bash
export GROQ_API_KEY="..."
export GEMINI_API_KEY="..."
export CEREBRAS_API_KEY="..."
export OPENROUTER_API_KEY="..."

export CORTEX_ENABLE_REAL_PROVIDERS=true
```

If you also want live execution instead of probes only:

```bash
export CORTEX_ENABLE_REAL_EXECUTION=true
```

## Check Status

```bash
target/debug/cortex provider list
target/debug/cortex provider free-doctor
```

## Safe Provider Probe

```bash
target/debug/cortex provider probe --provider groq
target/debug/cortex provider probe --provider gemini
target/debug/cortex provider probe --provider cerebras
target/debug/cortex provider probe --provider openrouter

# optional model override
target/debug/cortex provider probe --provider groq --model llama-3.1-8b-instant
```

## Probe History

```bash
target/debug/cortex provider probe-history
target/debug/cortex provider probe-history --provider groq
```

## Important Notes

- API keys are read from environment variables only and are never stored in SQLite.
- The desktop UI and browser dashboard show provider readiness, not raw key values.
- Real provider behavior stays disabled until `CORTEX_ENABLE_REAL_PROVIDERS=true`.
- Full live execution additionally requires `CORTEX_ENABLE_REAL_EXECUTION=true`.
- Provider probes are minimal health checks, not full partner workflow runs.

## If A Key Was Exposed

Rotate that key immediately in the provider console before continuing.
