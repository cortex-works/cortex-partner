# Real Execution Bridge

## Overview

Phase 1.37 implements a production-safe real execution bridge that allows controlled LLM provider calls through the CLI.

## Gates

All real execution requires explicit opt-in via environment variables:

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
```

Without both gates set to `true`, real execution is disabled.

## CLI Commands

```bash
# Dry-run (no provider call)
cortex exec dry-run --text "Your task here"

# Real execution with specific provider
cortex exec real --text "Your task here" --provider ollama --model qwen3.5:4b
cortex exec real --text "Your task here" --provider groq
cortex exec real --text "Your task here" --provider cerebras

# Auto-select provider from health recommendation
cortex exec real --text "Your task here" --auto

# With fallback enabled
cortex exec real --text "Your task here" --groq --allow-fallback

# View execution history
cortex exec history

# View execution status
cortex exec status <request_id>

# View attempt chain
cortex exec attempts <request_id>
```

## Supported Providers

- Ollama (Local) — qwen3.5:4b
- Groq — llama-3.1-8b-instant
- Cerebras — llama3.1-8b
- Gemini — gemini-2.5-flash-lite (via fallback)
- OpenRouter — openrouter/free (fallback only)

## Safety

- No API keys stored in database
- No raw prompts stored (prompt_hash only)
- No raw full output stored (output_preview capped)
- All attempts audited with hashes, status, latency, and error classification
- Real execution only through CLI, not dashboard
- Dashboard remains mock-only

## Fallback

When `--allow-fallback` is set, the bridge tries:
1. Primary provider (user-specified or auto-recommended)
2. Fallback provider (Groq → Ollama, Gemini → Groq, etc.)

Each attempt is recorded independently.

## Remaining Limitations

- No dashboard real execution
- No autonomous write tools
- No LanceDB semantic memory
- No LLM-as-judge evaluation
- No CI/CD automation
