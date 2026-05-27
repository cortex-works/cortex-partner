# Cortex Partner Desktop Control Room

This app is the active React-based desktop shell for Cortex Partner setup, provider review, CLI engine validation, and MCP onboarding.

It supports two operator modes:

- Tauri desktop mode, which uses the local Rust command surface directly.
- Browser preview mode, which proxies `/api` requests to `cortex dashboard serve` so Playwright and frontend review can exercise the same UI with live config data.

## Local Development

Install dependencies once:

```bash
cd apps/desktop
npm install
```

Run the browser preview against the local dashboard API:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787

cd apps/desktop
CORTEX_DASHBOARD_PROXY_TARGET=http://127.0.0.1:8787 npm run dev
```

Run the real desktop shell through Tauri:

```bash
cd apps/desktop
npm run tauri:dev
```

## Verification

```bash
cd apps/desktop
npm run typecheck
npm test
npm run build
npm run static-safety
npm run e2e
```

`npm run e2e` uses the browser preview and expects `cortex dashboard serve` to be running on the configured proxy target.
