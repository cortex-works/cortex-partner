# Cache Architecture

## Status

Implemented in Phase 1.22. See `docs/phase1.22-cache-layer-mvp.md` for full details.

## Goals

The cache layer improves hot dashboard reads and repeated summary access without changing the durable system of record.

## Storage Roles

### SQLite

SQLite remains the source of truth for cortex-partner.
It continues to store:

- jobs
- results
- audit rows
- provider runtime state
- council state
- arena state
- scorecards

SQLite should not be replaced with LanceDB.
API keys must remain outside SQLite and stay in environment variables only.

### In-Memory Cache

Use an in-memory TTL cache for hot dashboard and status reads.

Recommended early entries:

- provider config snapshots
- CLI engine config snapshots
- tool catalog
- MCP resource list
- latest validation report

Properties:

- short TTL
- process-local only
- safe to rebuild from SQLite or live read-only inspection
- optimized for low-latency dashboard/status views

### SQLite Durable KV Cache

Use a durable SQLite KV cache for computed summaries and reusable snapshots that are safe to recompute but useful to persist.

Recommended entries:

- project resume briefs
- dashboard snapshots
- partner recommendation summaries
- arena leaderboard summaries
- council report summaries
- provider or CLI status snapshots

Properties:

- durable across process restarts
- derived data only
- invalidation can be TTL-based, hash-based, or explicit refresh
- never the authoritative source for raw operational truth

### Optional LanceDB Later

LanceDB is optional later.
It is not the source of truth.
It should be treated only as a semantic memory or vector index layer if added.

Recommended future uses:

- similar-history search
- semantic session recall
- project memory embeddings
- council output retrieval

LanceDB should remain additive to SQLite, not a replacement for SQLite.

## Recommended Table

A durable SQLite cache table can be introduced later with this shape:

```sql
CREATE TABLE cache_entries (
  namespace TEXT NOT NULL,
  cache_key TEXT NOT NULL,
  value_json TEXT NOT NULL,
  input_hash TEXT,
  expires_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  PRIMARY KEY(namespace, cache_key)
);
```

Recommended fields:

- `namespace TEXT`
- `cache_key TEXT`
- `value_json TEXT`
- `input_hash TEXT`
- `expires_at TEXT`
- `created_at TEXT`
- `updated_at TEXT`
- `PRIMARY KEY(namespace, cache_key)`

## Cache Layer Guidance

- Keep cache outputs secret-safe
- Do not return raw secrets to dashboard clients
- Prefer explicit namespaces per domain
- Use bounded TTLs for hot reads
- Keep refresh flows manual or deterministic in early prototype phases
- Do not add heavy invalidation complexity yet

## Summary

The planned cache stack is:

1. SQLite as source of truth
2. In-memory TTL cache for hot reads
3. SQLite durable KV cache for summaries and snapshots
4. Optional LanceDB semantic memory later

## Current Implementation Note (Phase 1.20-QC)

- cache status is exposed through dashboard API endpoint `GET /api/cache/status`
- `lancedb_semantic_memory` currently reports `optional_future`
- SQLite remains source of truth; no LanceDB replacement is in scope

## Phase 1.24 Benchmark Cache Note

- Benchmark summary endpoints are cached under namespace `benchmark`.
- `GET /api/benchmarks/partners` and `GET /api/benchmarks/compare` use memory TTL cache (45s) and SQLite KV snapshot cache.
- `POST /api/cache/refresh` clears both `dashboard` and `benchmark` namespaces.
- `POST /api/setup/cache/refresh` keeps setup/dashboard behavior and does not need benchmark invalidation.
- Cached benchmark JSON remains secret-safe: no API keys, no raw prompts, no provider output payloads.

## Phase 1.25-QC Matchmaker Cache Note

- Matchmaker plan previews are cached under namespace `matchmaker`.
- Cache key is `matchmaker_plan:<sha256>` from request fields and does not contain raw `task_summary` text.
- Cached JSON remains preview-only (`dry_run: true`, `prompt_execution: false`).
- Cached JSON is secret-safe: tests validate no raw `SECRET_SHOULD_NOT_APPEAR` and no token-like patterns (`sk-`, `ghp_`, `AIza`).
- `POST /api/cache/refresh` clears `dashboard`, `benchmark`, and `matchmaker` namespaces.

## Browser Dashboard Note (Phase 1.21)

- Browser dashboard UI is now served at `/` by the local dashboard server.
- Browser UI reads cache placeholder status via `GET /api/cache/status`.
- cache refresh remains a safe placeholder action via `POST /api/cache/refresh`.
- no provider completion or CLI prompt execution is enabled by default in browser dashboard flows.

Next implementation phase for cache work: Phase 1.22 Cache Layer MVP.
