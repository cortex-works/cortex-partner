# Install Guide

## Requirements

- Rust stable via [rustup](https://rustup.rs)
- Node.js and npm for the desktop UI
- macOS users: Xcode Command Line Tools
- Ollama only if you want the local-model path
- Provider API keys only if you want cloud-provider probes or real execution

## First-Time Setup

```bash
git clone https://github.com/cortex-works/cortex-partner.git
cd cortex-partner

cp .env.example .env
source .env

cargo build
target/debug/cortex config validate
target/debug/cortex provider free-doctor
```

What this gives you:

- a local CLI at `target/debug/cortex`
- a local SQLite data directory at `~/.cortex` by default
- bundled provider config from `config/default-providers.json`

## Start The Desktop Control Room

The preferred UI is the React-based Tauri desktop control room in `apps/desktop`.

```bash
cd apps/desktop
npm install
npm run tauri:dev
```

For a local desktop build:

```bash
cd apps/desktop
npm run tauri:build
```

## Browser Preview For The Desktop UI

If you want to use the same React UI in a browser tab, run the dashboard API first and then start the desktop frontend in browser-preview mode.

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787

cd apps/desktop
CORTEX_DASHBOARD_PROXY_TARGET=http://127.0.0.1:8787 npm run dev
```

## Browser Dashboard Fallback

The local dashboard API can also be used directly in the browser:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787
```

Open `http://127.0.0.1:8787` in your browser.

If you want the standalone browser bundle and it has not been built yet:

```bash
cd apps/web
npm install
npm run build
cd ../..
```

## MCP Server Setup

If you want to use Cortex Partner from an MCP-capable editor client, follow [docs/mcp-server-setup.md](mcp-server-setup.md).

## Provider Setup

For provider keys, real-provider gates, and probe commands, see:

- [docs/configuration.md](configuration.md)
- [docs/free-provider-setup.md](free-provider-setup.md)

## Typical First Commands

```bash
target/debug/cortex provider list
target/debug/cortex partner sync
target/debug/cortex partner workflow --use-case repo_summary --mock-tools --compact --json
target/debug/cortex alpha guide
```

## Optional Real Provider Execution

Real execution is separate from the alpha/demo path and requires explicit env gates:

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true

target/debug/cortex exec real --text "Say OK" --provider ollama_local --model qwen3.5:4b
target/debug/cortex exec real --text "Say OK" --provider groq
```

## Local Data And Backups

By default, local state lives under `~/.cortex` and the main database is `~/.cortex/cortex.db`.

Useful commands:

```bash
target/debug/cortex data status
target/debug/cortex data backup
target/debug/cortex data backups
target/debug/cortex data restore
```

Set `CORTEX_DATA_DIR` if you want to move the whole data directory.

## Troubleshooting

See [docs/troubleshooting.md](troubleshooting.md) for common startup, desktop, provider, and data issues.
