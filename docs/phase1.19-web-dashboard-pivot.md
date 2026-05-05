# Phase 1.19 — Web Dashboard Pivot

## Decision

Phase 1.19 formally pivots cortex-partner away from desktop-first Tauri delivery toward a browser Web Dashboard backed by a local Rust HTTP API.

This phase is planning and cleanup only.
It does not implement the full Web UI yet.

## Why

- Browser UI is easier to maintain than a native desktop packaging track
- There is no platform packaging burden for the active prototype
- Backend processing already runs locally, so a local HTTP surface is enough
- One browser UI can work across macOS, Linux, and Windows
- This reduces delivery friction and keeps prototype iteration fast

## New Architecture

```text
Browser
	↓ HTTP localhost
cortex dashboard serve
	↓
Rust backend services
	├─ SQLite source of truth
	├─ in-memory cache
	├─ SQLite durable KV cache
	├─ optional LanceDB semantic memory later
	├─ provider registry
	├─ CLI engine registry
	├─ MCP server status
	├─ tool broker
	├─ arena/benchmark
	└─ council/matchmaker
```

Storage direction for this plan:

- SQLite remains the source of truth
- SQLite is not replaced with LanceDB
- LanceDB may be added later only as an optional semantic memory or vector index
- Cache planning now includes an in-memory TTL layer plus durable SQLite cache entries for dashboard summaries and snapshots

## Proposed Command

```bash
cortex dashboard serve --host 127.0.0.1 --port 8787
```

## API-First Goal

- The browser UI must consume the same local HTTP API used by future operator tooling
- No secrets should be returned to the browser UI
- No real provider completion execution by default
- No real CLI prompt execution by default

## Frozen / Deprecated Direction

Keep existing desktop code, but do not expand it in active prototype work.

- Tauri desktop packaging and release matrix work
- Desktop installer, signing, and notarization work
- GitHub Actions release automation track
- Paid CI/CD rollout
- Playwright and `tauri-mcp` test track
- Heavy QA or release automation before prototype delivery

## New Active Roadmap

- Phase 1.19 Web Dashboard Pivot
- Phase 1.20 Local HTTP API MVP
- Phase 1.21 Browser Dashboard MVP
- Phase 1.22 Cache Layer MVP
- Phase 1.23 Provider/CLI Setup Flow
- Phase 1.24 Partner Benchmark UX
- Phase 1.25 LanceDB Semantic Memory Optional
- Phase 1.26 Mixed Mode / Matchmaker UX
- Phase 1.27 Prototype UX Polish + Guided Demo Flow (complete)
- Phase 1.28 Final Prototype QC / Alpha Prep (complete)

## Prototype Guardrails

- No GitHub Actions in active prototype scope
- No paid CI/CD in active prototype scope
- Local verification only during prototype phases
- No desktop packaging in active prototype scope
- No real provider completion execution by default
- No real CLI prompt execution by default
- No secrets in UI
- Minimal QA during prototype phases
- Final QC completed in Phase 1.28 (alpha readiness notes in docs/phase1.28-alpha-readiness.md)

## Notes

Existing desktop/Tauri code remains available as experimental/frozen reference and should not be deleted in this phase.

Phase 1.20 and Phase 1.20-QC are now complete on top of this pivot:

- local dashboard API command and routes are implemented
- dashboard API module split is complete
- startup DB migration guardrail is in place
- `GET /api/cli-engines` is summary-only (no auto-probe)
- manual probe remains in `POST /api/cli-engines/probe`
- warning/error text paths are redacted and capped

Phase 1.21 Browser Dashboard MVP is now complete on top of this pivot.

Current next active phase: Phase 1.22 Cache Layer MVP.
