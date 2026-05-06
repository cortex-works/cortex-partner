# Browser Dashboard (v0.1-alpha)

Lightweight browser dashboard for the local Cortex server. Part of the Cortex Partner v0.1 Local Alpha hobby OSS release.

## Quick Start

```bash
npm install
npm run dev       # development server
npm run build     # production build to dist/
npm run test      # run tests
npm run check     # typecheck + test + build
```

The dashboard consumes local API routes under `/api/*` from `cortex dashboard serve`.

## Architecture

- `src/main.ts` — entry point, mounts dashboard
- `src/dashboard_ui.ts` — UI rendering and interaction
- `src/api.ts` — typed API client
- `src/types.ts` — TypeScript interfaces
- `src/safety.ts` — redaction, escape, capping
- `src/render_helpers.ts` — safe DOM text assignment

## Safety

- Dynamic values render through safe DOM text paths (no innerHTML injection)
- Secret-like strings redacted, long text capped
- No Execute Real from dashboard by default
- No real provider calls from dashboard without explicit triple env gate
- No API key storage or display
