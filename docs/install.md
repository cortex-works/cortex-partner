# Install Guide

## Requirements

- Rust stable via [rustup](https://rustup.rs)
- Node.js and npm only if you want to build [apps/web](../apps/web)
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

## Preferred UI Path: Desktop Control Room

The preferred operator UI is now the React-based Tauri desktop control room in `apps/desktop`.

Install the desktop frontend:

```bash
cd apps/desktop
npm install
cd ../..
```

For browser-preview frontend work and Playwright validation, start the dashboard API first:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787

cd apps/desktop
CORTEX_DASHBOARD_PROXY_TARGET=http://127.0.0.1:8787 npm run dev
```

For the full desktop shell:

```bash
cd apps/desktop
npm run tauri:dev
```

## Start the Local Dashboard

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787
```

Open `http://127.0.0.1:8787` in your browser.

The browser dashboard remains available as a lightweight HTTP UI and as the API/proxy backend for desktop browser-preview mode.

To inspect the registered API surface without starting the browser:

```bash
target/debug/cortex dashboard routes
```

## MCP Server Setup (Real Use)

Build and verify the MCP server binary:

```bash
cargo build --release --bin cortex-mcp

# protocol acceptance proof
./scripts/real-workflow-mcp.sh
./scripts/v0.1-mcp-acceptance.sh
./scripts/mcp-smoke.sh
```

Then configure your MCP client to launch the stdio server command:

```bash
./scripts/run-cortex-mcp.sh
```

The launcher is the recommended entrypoint because it loads `.env`, keeps provider routing dynamic, rejects stale compiled MCP binaries, and falls back to `cargo run` when needed.

Default discovery stays intentionally small: `tools/list` advertises 14 tools by default for editor UX. Deep write-safety metadata tools are still callable directly and can be rediscovered by clients that request `include_hidden=true`.

For a full live/provider-backed MCP matrix after setup:

```bash
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/safe-run.sh --label mcp-tool-matrix --timeout 600 --log /tmp/mcp-tool-matrix.log -- \
	bash ./scripts/mcp-tool-matrix-proof.sh
```

For full config examples and troubleshooting, see [docs/mcp-server-setup.md](mcp-server-setup.md).

## Optional Browser App Build

The dashboard API works without building the web app. Build [apps/web](../apps/web) only if you want the standalone browser bundle:

```bash
cd apps/web
npm install
npm run build
cd ../..
```

For active frontend work:

```bash
cd apps/web
npm run dev
```

For real browser UI verification with Playwright:

```bash
cd apps/web
npx playwright install chromium
npm run e2e:v01 -- e2e/v01-alpha-dashboard.spec.ts
npm run e2e:v01 -- e2e/v01-browser-controls.spec.ts
npm run e2e:v01 -- e2e/mobile-dashboard.spec.ts --project=mobile-chromium
npm run e2e:screenshots
```

`npm run e2e:screenshots` now regenerates the managed desktop and mobile dashboard screenshots under `artifacts/ui-overview/` and clears stale PNG artifacts from older proof layouts before writing a fresh manifest.

For desktop React UI verification with Playwright:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787

cd apps/desktop
npm run e2e
```

The desktop Playwright suite runs against the browser-preview mode so the React control room is exercised with live config and validation data.

## Provider Setup

### Local Ollama Path

```bash
ollama serve
ollama pull qwen3.5:4b

target/debug/cortex provider probe --provider ollama_local
```

### Cloud Provider Path

Set the API keys you want in `.env`, then re-source it:

```bash
source .env
target/debug/cortex provider list
target/debug/cortex provider free-doctor
target/debug/cortex provider probe --provider groq --try-fallbacks
```

## Typical First Commands

```bash
# Sync provider-backed partner profiles into local storage
target/debug/cortex partner sync

# Run a mock-safe partner workflow pack
target/debug/cortex partner workflow --use-case repo_summary --mock-tools --compact --json

# Ask the deterministic matchmaker for a suggestion
target/debug/cortex matchmaker suggest --task "summarize this repo"

# Show alpha demo guidance
target/debug/cortex alpha guide
```

## Optional Real Provider Execution

Real execution is separate from the alpha demo flow and requires explicit env gates:

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true

target/debug/cortex exec real --text "Say OK" --provider ollama_local --model qwen3.5:4b
target/debug/cortex exec real --text "Say OK" --provider groq
```

## Local Data and Backups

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

See [docs/troubleshooting.md](troubleshooting.md) for common startup, provider, and data issues.
