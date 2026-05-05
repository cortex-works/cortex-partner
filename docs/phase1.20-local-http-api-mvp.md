# Phase 1.20 — Local HTTP API MVP

## Status

Phase 1.20 is complete.
Phase 1.20-QC is complete.

This phase now represents implemented behavior, not planning-only scope.

## Implemented Commands

```bash
cortex dashboard serve --host 127.0.0.1 --port 8787
cortex dashboard routes
```

## Implemented Endpoints

Read-only:

- `GET /api/status`
- `GET /api/config/status`
- `GET /api/providers`
- `GET /api/cli-engines`
- `GET /api/cli-engines/validations`
- `GET /api/tools`
- `GET /api/partners`
- `GET /api/arena/runs`
- `GET /api/council/plans`
- `GET /api/cache/status`

Safe manual actions:

- `POST /api/config/validate`
- `POST /api/cli-engines/probe`
- `POST /api/cache/refresh`

## Security and Guardrails

- bind defaults to localhost
- non-local bind requires explicit `--allow-lan`
- local-origin CORS policy enforced
- no secrets in API responses
- no provider completion by default
- no CLI prompt execution by default
- warning/error strings are redacted and capped

## Phase 1.20-QC Outcomes

- dashboard API split into focused modules:
  - `mod.rs`
  - `routes.rs`
  - `state.rs`
  - `response.rs`
  - `security.rs`
  - `handlers.rs`
- DB migration moved to dashboard startup (`DashboardState::try_new`)
- `GET /api/cli-engines` no longer auto-probes executables
- manual probe remains only in `POST /api/cli-engines/probe`
- dashboard smoke script strengthened and env-gated:
  - `CORTEX_ENABLE_DASHBOARD_SMOKE=true ./scripts/dashboard-smoke.sh`

## Data Boundaries

- SQLite remains source of truth
- cache endpoint remains placeholder (`lancedb_semantic_memory: optional_future`)
- LanceDB remains optional and additive only in later phases

## Next Phase

Phase 1.21 — Browser Dashboard MVP (complete)

## Phase 1.21 Follow-Up

The local HTTP API from Phase 1.20/1.20-QC is now the backend foundation for the browser dashboard MVP:

- `cortex dashboard serve --host 127.0.0.1 --port 8787` serves browser UI at `/`
- API remains under `/api/*`
- static assets are served from `apps/web/dist` when available
- fallback HTML is returned when `apps/web/dist` is not present
- no provider completion by default
- no CLI prompt execution by default
- no secret values displayed

Next implementation phase: Phase 1.22 — Cache Layer MVP.
