# Troubleshooting

## The Tauri desktop window does not start

Install the desktop dependencies and try again:

```bash
cd apps/desktop
npm install
npm run tauri:dev
```

On macOS, confirm Xcode Command Line Tools are installed:

```bash
xcode-select --install
```

## Browser preview or browser dashboard shows no data

Make sure the dashboard API is running first:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787
```

For desktop browser-preview mode, start the React frontend after the API:

```bash
cd apps/desktop
CORTEX_DASHBOARD_PROXY_TARGET=http://127.0.0.1:8787 npm run dev
```

## Browser dashboard page is blank

If the standalone browser bundle has not been built yet:

```bash
cd apps/web
npm install
npm run build
cd ../..
```

Then restart `target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787`.

## Provider shows "Missing key"

Reload your environment and re-check provider readiness:

```bash
source .env
target/debug/cortex provider free-doctor
```

## Ollama is not responding

Start Ollama and pull the default model:

```bash
ollama serve
ollama pull qwen3.5:4b
```

## Port 8787 is already in use

Use a different port:

```bash
target/debug/cortex dashboard serve --port 8788
```

Or stop the existing server:

```bash
pkill -f "dashboard serve"
```

## Real provider calls are blocked

Enable the required gates:

```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
```

## Database errors or corrupted local state

Check the current data directory first:

```bash
target/debug/cortex data status
```

If you want a clean local test directory:

```bash
export CORTEX_DATA_DIR=/tmp/cortex-test
```

If you intentionally want to reset local state:

```bash
rm -rf ~/.cortex/
```

## Getting Help

- [docs/install.md](install.md)
- [docs/configuration.md](configuration.md)
- [docs/free-provider-setup.md](free-provider-setup.md)
- [docs/mcp-server-setup.md](mcp-server-setup.md)
- [docs/alpha-user-guide.md](alpha-user-guide.md)
