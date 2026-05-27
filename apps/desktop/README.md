# Cortex Partner Desktop Control Room

This is the active React/Tauri desktop UI for Cortex Partner.

## Start The Desktop UI

```bash
cd apps/desktop
npm install
npm run tauri:dev
```

## Browser Preview

If you want to use the same React UI in a browser tab:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787

cd apps/desktop
CORTEX_DASHBOARD_PROXY_TARGET=http://127.0.0.1:8787 npm run dev
```

## Local Desktop Build

```bash
cd apps/desktop
npm run tauri:build
```

## What The Control Room Covers

- setup and config review
- provider readiness
- CLI engine validation state
- MCP snippet generation
- diagnostics and local path visibility

For the full first-run flow, use [docs/install.md](../../docs/install.md).
