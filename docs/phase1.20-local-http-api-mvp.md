# Phase 1.20 — Local HTTP API MVP

## Goal

Phase 1.20 introduces the plan for a local Rust HTTP API that the browser dashboard will consume.

This phase is still planning only.
It does not implement the API server in this document.

## API Shape

The MVP should use JSON REST over localhost.
The recommended implementation path is `axum`.

The browser dashboard and any future local operator surface should consume the same local HTTP API.

## Proposed Serve Command

```bash
cortex dashboard serve --host 127.0.0.1 --port 8787
```

## Planned Read-Only Endpoints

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

These endpoints are intended to expose safe status, catalog, and summary data for the dashboard.

## Planned Manual Safe Actions

- `POST /api/config/validate`
- `POST /api/cli-engines/probe`
- `POST /api/cache/refresh`
- `POST /api/arena/run`
- `POST /api/council/plan`

These actions should remain operator-driven and safe by default.
They should not trigger real provider completion execution by default.
They should not trigger real CLI prompt execution by default.

## Security

MVP security posture:

- bind to `127.0.0.1` by default
- no auth for localhost-only MVP
- no secrets returned in responses
- no provider completion by default
- no CLI prompt execution by default
- CORS locked down
- later optional auth token if a broader local exposure model is needed

## Caching and Data Boundaries

- SQLite remains the source of truth
- In-memory cache can accelerate hot status/dashboard reads
- SQLite durable KV cache can persist computed summaries and snapshots
- Optional LanceDB support may arrive later for semantic memory only

## Tech Recommendation

- `axum`
- JSON REST
- optional SSE later for status streaming
- no gRPC for browser MVP

## Non-Goals

- no remote multi-user deployment in MVP
- no external auth provider integration in MVP
- no desktop-specific API surface
- no secrets UI
- no write-capable autonomous actions
