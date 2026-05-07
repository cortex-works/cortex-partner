# Install Guide

## Requirements

- Rust toolchain (stable, via [rustup](https://rustup.rs))
- Node.js + npm (for web dashboard, optional if using pre-built)
- Ollama (optional, for local LLM provider)
- SQLite (included via Rust crate, no system install needed)

## Quick Install

```bash
# Clone
git clone https://github.com/cortex-works/cortex-partner.git
cd cortex-partner

# Build
cargo build --release

# Build web dashboard (optional, fallback HTML available)
cd apps/web && npm install && npm run build && cd ../..
```

## Run Dashboard

```bash
./target/release/cortex dashboard serve --host 127.0.0.1 --port 8787
```

Open http://127.0.0.1:8787 in your browser.

## Development Mode

```bash
# Terminal 1: dashboard server
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 8787

# Terminal 2: web dev server (optional, for frontend changes)
cd apps/web && npm run dev
```

## Provider Setup

```bash
# Copy example env file
cp .env.example .env

# Edit .env with your keys (never commit .env!)
# Then source it:
source .env

# Check provider status
./target/release/cortex provider free-doctor
./target/release/cortex provider health
./target/release/cortex provider recommend
```

## Real Provider Execution (CLI only, optional)

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true

# Run with local Ollama
./target/release/cortex exec real --text "Say OK" --provider ollama --model qwen3.5:4b

# Run with Groq
./target/release/cortex exec real --text "Say OK" --provider groq
```

## Data Directory

Default: `~/.cortex/cortex.db` (set `CORTEX_DATA_DIR` to override).

All data stores locally in SQLite. No cloud upload.

## Troubleshooting

See `docs/troubleshooting.md` for common issues.

## Limitations (v0.1)

- Dashboard real execution requires explicit triple env gate + typed confirmation
- No cloud hosting / SaaS
- No multi-user auth
- No production monitoring
- Provider quotas may rate-limit free tier usage
