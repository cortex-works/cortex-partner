cortex-partner v0.1.0-alpha.1

cortex-partner is a hobby open-source local-first LLM routing sidecar. It sits between a frontier coding agent (Claude Code, Cline, etc.) and a pool of free or local LLM workers, handling routing, rate limits, and compact result handling.

**Status: v0.1.0-alpha.1 — Initial Local Alpha. Not production software.**

See [RELEASE_NOTES.md](RELEASE_NOTES.md) and [CHANGELOG.md](CHANGELOG.md).

## Supported Providers

| Provider | Kind | Status |
|---|---|---|
| Ollama (Local) | Local | Validated (qwen3.5:4b) |
| Groq | Free Cloud | Validated |
| Google Gemini | Free Cloud | Validated via fallback |
| Cerebras | Free Cloud | Validated |
| OpenRouter | Free Cloud | Fallback only |

## Quick Start

```bash
git clone https://github.com/cortex-works/cortex-partner.git
cd cortex-partner
cp .env.example .env  # edit with your provider keys
source .env
cargo build --release
cd apps/web && npm install && npm run build && cd ../..
./target/release/cortex dashboard serve --host 127.0.0.1 --port 8787
```

Open http://127.0.0.1:8787 in your browser.

## CLI Commands

```bash
cortex dashboard serve       # Start dashboard
cortex provider free-doctor   # Check provider setup
cortex provider health        # Provider health summary
cortex provider probe --provider groq  # Test a provider
cortex exec real --text "..." --provider ollama  # Real execution (CLI only)
cortex data status            # Local data info
cortex data export --output ./export  # Export safe bundle
cortex data backup             # Backup SQLite DB
cortex alpha guide             # Alpha user guide
```

Real execution requires env gates. See [Real Execution Bridge](docs/real-execution-bridge.md).

## Architecture

```
cortex-core/      — Domain types, registry, limits, routing
cortex-storage/   — SQLite WAL persistence
cortex-adapters/  — Model adapters (OpenAI, Gemini, Ollama, Mock)
cortex-cli/       — CLI and dashboard API
cortex-mcp/       — MCP JSON-RPC stdio server (6 read-only tools)
apps/web/         — Browser dashboard (Vite + TypeScript)
```

## Docs

- [Install Guide](docs/install.md)
- [Configuration](docs/configuration.md)
- [Troubleshooting](docs/troubleshooting.md)
- [Local Alpha Scope](docs/local-alpha-scope.md)
- [Free Provider Setup](docs/free-provider-setup.md)
- [Real Execution Bridge](docs/real-execution-bridge.md)

## Limitations

- Not production software
- Dashboard real execution is not available (CLI only)
- No cloud hosting / SaaS
- No multi-user auth
- No CI/CD
- Desktop/Tauri is frozen
- No write tools or autonomous execution
- Provider quotas may rate-limit free tiers

## Out of Scope

LanceDB, LLM-as-judge, write tools, enterprise auth, cloud deployment, CI/CD, additional providers.
