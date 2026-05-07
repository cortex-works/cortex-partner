# v0.1.0-alpha.1 Release Notes

## What is Cortex Partner

Cortex Partner is a hobby open-source local-first LLM routing sidecar. It sits between a coding assistant (like Claude Code) and a pool of free or local LLM models, handling routing, rate limits, and compact result handling.

## Who This Alpha Is For

Hobby developers who want to experiment with multi-provider LLM routing on their local machine. This is **not** production software.

## What Works

| Feature | Status |
|---|---|
| Browser local dashboard | `cortex dashboard serve` |
| Safe demo flow (mock execution) | One-click Run Safe Demo |
| Provider setup (Ollama, Groq, Gemini, Cerebras, OpenRouter) | Free-doctor, probe, health, recommend |
| CLI real execution (gated) | `cortex exec real` with env gates |
| Local data management | Export, backup, reset via `cortex data` |
| SQLite local storage | `~/.cortex/cortex.db` |
| Provider probe history | Persisted, viewable |
| Execution history | Persisted, viewable |
| API keys from env | `.env.example` template, never stored |
| MCP sidecar | 6 read-only tools for coding assistants |

## What Does NOT Work / Out of Scope

- Production stability or uptime guarantees
- Dashboard real execution (CLI only)
- Multi-user auth
- Cloud hosting / SaaS
- CI/CD / GitHub Actions
- Desktop/Tauri app (frozen)
- LanceDB semantic memory
- Write tools / autonomous execution
- LLM-as-judge
- Additional provider integrations
- Paid-first providers

## Security

- API keys from environment variables only
- No keys stored in SQLite
- `.env` is gitignored and never exported
- Export bundles exclude `.env` and raw prompts/outputs
- Dashboard real execution requires triple env gate + typed confirmation

## Quick Start

```bash
git clone https://github.com/cortex-works/cortex-partner.git
cd cortex-partner
cp .env.example .env  # edit with your keys
source .env
cargo build --release
./target/release/cortex dashboard serve
```

Open `http://127.0.0.1:8787`

## Known Limitations

- Free provider quotas may rate-limit usage
- OpenRouter free model may return empty content
- Gemini free tier has low rate limits
- Dashboard web bundle must be built separately: `cd apps/web && npm install && npm run build`
- Real execution requires explicit env gates
- No automatic fallback to multiple providers

## Upgrade / Reset

```bash
cortex data backup              # backup first
cortex data reset-all --dry-run # preview
cortex data status              # check data
```

## Report Issues

- Do not include `.env`, API keys, or raw outputs in bug reports
- Include `cortex data status` output
- Include `cortex provider health` output
- Describe what you expected vs what happened
