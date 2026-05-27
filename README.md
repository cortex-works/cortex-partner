# cortex-partner

cortex-partner is a local-first sidecar for coding assistants. The project now centers on three operator surfaces:

- the React/Tauri Desktop Control Room in `apps/desktop`
- the local dashboard API with a browser fallback UI
- the MCP stdio server for editor clients

Provider API keys can now be managed from the control room and stored as encrypted values in the local database. Real provider calls stay explicitly gated, and repository write execution remains disabled.

## Recommended Start

```bash
git clone https://github.com/cortex-works/cortex-partner.git
cd cortex-partner

cargo build

cd apps/desktop
npm install
npm run tauri:dev
```

That path gives you the active desktop control room for setup review, encrypted provider key management, CLI engine checks, MCP snippets, and diagnostics.

On first run, provider keys can be stored from the UI into the local SQLite database and encrypted with a machine-local master key file under your Cortex data directory. You no longer need `.env` for normal provider setup.

## Browser Fallback

If you want the browser UI instead of the native Tauri shell:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787
```

Open `http://127.0.0.1:8787` in your browser.

If you want the desktop React UI in browser-preview mode:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787

cd apps/desktop
CORTEX_DASHBOARD_PROXY_TARGET=http://127.0.0.1:8787 npm run dev
```

Browser-preview mode now supports the same management flows for provider enablement, encrypted key storage, CLI engine toggles, dynamic tools, and MCP resource toggles.

## MCP Setup

Build the MCP server binary and use the launcher script in your editor client:

```bash
cargo build --release --bin cortex-mcp
./scripts/run-cortex-mcp.sh
```

Full client configuration examples are in [docs/mcp-server-setup.md](docs/mcp-server-setup.md).

## Common Commands

| Goal | Command |
|---|---|
| Validate config | `target/debug/cortex config validate` |
| Check provider readiness | `target/debug/cortex provider free-doctor` |
| List configured providers | `target/debug/cortex provider list` |
| Start dashboard API | `target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787` |
| Open alpha guide | `target/debug/cortex alpha guide` |
| Run a mock-safe partner workflow | `target/debug/cortex partner workflow --use-case repo_summary --mock-tools --compact --json` |
| Suggest a partner for a task | `target/debug/cortex matchmaker suggest --task "summarize this repo"` |
| Show dashboard routes | `target/debug/cortex dashboard routes` |

Optional real execution stays env-gated:

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true

target/debug/cortex exec real --text "Say OK" --provider ollama_local --model qwen3.5:4b
```

## User Guides

- [docs/install.md](docs/install.md) for install and first-run steps
- [docs/configuration.md](docs/configuration.md) for environment variables and runtime settings
- [docs/free-provider-setup.md](docs/free-provider-setup.md) for provider setup
- [docs/mcp-server-setup.md](docs/mcp-server-setup.md) for MCP client wiring
- [docs/alpha-user-guide.md](docs/alpha-user-guide.md) for the mock-safe alpha flow
- [docs/troubleshooting.md](docs/troubleshooting.md) for common startup and provider issues

## Safety Boundary

- Provider API keys are stored in the encrypted local vault by default; explicit environment variables still override the vault for temporary or CI-style sessions.
- Real provider calls require `CORTEX_ENABLE_REAL_PROVIDERS=true`.
- Real execution additionally requires `CORTEX_ENABLE_REAL_EXECUTION=true`.
- The dashboard and MCP surfaces remain read-first.
- Repository write execution is still disabled; write planning remains preview-only.
