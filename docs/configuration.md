# Configuration

## Environment Variables

Copy `.env.example` to `.env` and edit:

```bash
cp .env.example .env
# Edit .env with your keys
source .env
```

**Never commit `.env` to git.** It is already in `.gitignore`.

## Provider Keys (all optional)

| Variable | Provider | Notes |
|---|---|---|
| `GROQ_API_KEY` | Groq | Fastest free cloud. Get from https://console.groq.com |
| `GEMINI_API_KEY` | Google Gemini | Free. Get from https://aistudio.google.com/apikey |
| `CEREBRAS_API_KEY` | Cerebras | Free tier. Get from https://cerebras.ai |
| `OPENROUTER_API_KEY` | OpenRouter | Multi-model router. Get from https://openrouter.ai |

## Execution Gates

| Variable | Purpose | Default |
|---|---|---|
| `CORTEX_ENABLE_REAL_PROVIDERS` | Enable cloud provider adapters | `false` |
| `CORTEX_ENABLE_REAL_EXECUTION` | Enable real provider calls via CLI | `false` |
| `CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION` | Enable dashboard real execution | `false` |

All real execution is **disabled by default**. Enable only when needed.

## Local Settings

| Variable | Purpose | Default |
|---|---|---|
| `CORTEX_DATA_DIR` | SQLite data directory | `~/.cortex/` |
| `CORTEX_DASHBOARD_HOST` | Dashboard bind address | `127.0.0.1` |
| `CORTEX_DASHBOARD_PORT` | Dashboard port | `8787` |
| `CORTEX_CONFIG_PATH` | Provider config path | `config/default-providers.json` |

## Safety Policy Overrides (advanced)

| Variable | Purpose |
|---|---|
| `CORTEX_REAL_EXECUTION_KILL_SWITCH` | Emergency kill switch |
| `CORTEX_REAL_EXECUTION_DAILY_REQUEST_LIMIT` | Max requests per day |
| `CORTEX_REAL_EXECUTION_DAILY_TOKEN_LIMIT` | Max tokens per day |
| `CORTEX_REAL_EXECUTION_MAX_OUTPUT_TOKENS` | Max output tokens per request |
| `CORTEX_REAL_EXECUTION_PROVIDER_ALLOWLIST` | Comma-separated allowed providers |

## Provider Config

Default providers are defined in `config/default-providers.json`. Override with `CORTEX_CONFIG_PATH`.

The file defines available providers, models, rate limits, and probe models. No API keys are stored here.
