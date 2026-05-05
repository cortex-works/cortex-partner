# Phase 1.22 — Cache Layer MVP

## Status

Phase 1.22 is complete.

## Goals

Lean cache layer for hot dashboard/API reads and computed summaries.

- In-memory TTL cache (`MemoryCache`) for hot dashboard reads.
- SQLite durable KV cache (`cache_entries` table) for computed summaries and snapshots.
- Real cache status/refresh endpoints replacing placeholder responses.
- Browser dashboard shows live cache metrics.

## Components Delivered

### cortex-core: MemoryCache

`cortex-core/src/cache.rs`

- `MemoryCache` wraps `Arc<Mutex<Inner>>` for thread-safe access.
- Namespace + key addressing.
- Per-entry TTL via `expires_at: Option<Instant>`.
- `CacheStats` struct with `entries`, `hits`, `misses`, `expired`, `puts`.
- `get()` uses a two-stage read/mutate pattern to satisfy the borrow checker.

### cortex-storage: CacheStore

`cortex-storage/src/cache_store.rs`

- `CacheStore` backed by the `cache_entries` SQLite table.
- Operations: `put`, `get`, `get_if_not_expired`, `delete`, `list`, `purge_expired`, `clear_namespace`, `count_by_namespace`, `count_expired`.
- TTL stored as `expires_at TEXT` (ISO 8601 UTC).
- `MAX_LIST_LIMIT = 500`.

### cortex-storage: Schema

`cortex-storage/src/schema.rs`

```sql
CREATE TABLE IF NOT EXISTS cache_entries (
    namespace  TEXT NOT NULL,
    cache_key  TEXT NOT NULL,
    value_json TEXT NOT NULL,
    input_hash TEXT,
    expires_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (namespace, cache_key)
);
CREATE INDEX IF NOT EXISTS idx_cache_entries_expires_at ON cache_entries(expires_at);
CREATE INDEX IF NOT EXISTS idx_cache_entries_namespace  ON cache_entries(namespace);
```

### cortex-cli: Dashboard cache integration

`cortex-cli/src/dashboard_api/`

- `DashboardState` owns `MemoryCache` and `last_cache_refresh_at`.
- Read endpoints (`/api/status`, `/api/config/status`, `/api/providers`, `/api/cli-engines`, `/api/tools`) follow: memory cache → SQLite KV cache → compute → store both.
- `GET /api/cache/status` returns real `MemoryCacheStats` + SQLite KV stats.
- `POST /api/cache/refresh` clears memory namespace, purges expired SQLite entries, updates timestamp.

#### Memory TTLs

| Endpoint         | Memory TTL |
|------------------|-----------|
| status_snapshot  | 1 s       |
| config_snapshot  | 10 s      |
| provider_summary | 10 s      |
| cli_engine_summary | 10 s    |
| tool_catalog_summary | 60 s  |

#### SQLite KV TTLs

| Key              | SQLite TTL |
|------------------|-----------|
| status_snapshot  | 5 s        |
| config_snapshot  | 60 s       |
| provider_summary | 60 s       |
| tool_catalog_summary | 300 s  |

### Browser dashboard

- `apps/web/src/types.ts`: `MemoryCacheStats`, `SqliteKvCacheStats`, `CacheStatusResponse`, `CacheRefreshResponse`.
- `apps/web/src/dashboard_ui.ts`: Cache section shows Memory Cache grid (enabled, entries, hits, misses, expired, puts), SQLite KV section (enabled, total_entries, expired_count), semantic memory status, last_refresh_at.

## Cache Namespace

Namespace: `dashboard`

Keys: `status_snapshot`, `config_snapshot`, `provider_summary`, `cli_engine_summary`, `tool_catalog_summary`

## Security Constraints

- API keys are never cached (env-only, never in SQLite).
- Raw prompts and raw model outputs are never cached.
- No secrets in cache values.

## LanceDB

LanceDB is **not added** in this phase. `lancedb_semantic_memory` reports `"optional_future"`.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all            # 445+ tests
./scripts/cli-smoke.sh
./scripts/mcp-smoke.sh
./scripts/dashboard-smoke.sh
./scripts/web-dashboard-smoke.sh
cd apps/web && npm run check  # 22 frontend tests
```

## Next Phase

Phase 1.23 — Provider/CLI Setup Flow
