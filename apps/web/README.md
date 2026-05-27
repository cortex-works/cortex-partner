# Browser Dashboard

This app is the optional browser fallback UI for Cortex Partner.

For normal use, start the dashboard API from the repository root:

```bash
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787
```

Then open `http://127.0.0.1:8787` in your browser.

If the standalone browser bundle has not been built yet:

```bash
cd apps/web
npm install
npm run build
```

For the preferred day-to-day operator UI, use the Tauri desktop control room in [apps/desktop](../desktop/README.md).
