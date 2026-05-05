# Phase 1.26 — Mixed Mode Plan Persistence + Mock Execution MVP

## Overview

Phase 1.26 introduces explicit plan persistence and mock execution in cortex-partner.  
Mock execution does **not** run provider adapters or CLI engines.  
It only updates local plan state for safety evaluation.  
Execution is **always explicit and always manual** — no plan is ever executed by default.

## What Was Built

### Storage (Module 1)
- New `mixed_mode_plans` SQLite table with indexed `project_id` and `status` columns
- `MixedModePlanStore` in `cortex-storage` with full CRUD:
  - `insert_mixed_mode_plan` — persists a new plan (status=`planned`)
  - `get_mixed_mode_plan` — fetch by plan_id
  - `list_mixed_mode_plans` — list by project_id with limit (capped at 100)
  - `update_mixed_mode_plan_status` — advance status
  - `update_mixed_mode_plan_child_jobs` — attach child job IDs after execution
  - `cancel_mixed_mode_plan` — only cancels `planned` or `running` plans
  - `count_by_status` — used by the status overview

### API Endpoints (Modules 2–4)

| Method | Path | Description |
|--------|------|-------------|
| POST | `/api/matchmaker/create-plan` | Persist a dry-run plan. Requires `confirm_create: true`. |
| GET | `/api/matchmaker/plans` | List plans for `project_id=default`. Cached 5s. |
| GET | `/api/matchmaker/plans/{plan_id}` | Full plan detail. Cached 5s per plan. |
| POST | `/api/matchmaker/plans/{plan_id}/cancel` | Cancel a `planned` or `running` plan. |
| POST | `/api/matchmaker/plans/{plan_id}/execute` | Execute a plan. Requires `confirm_execute: true`. |

**Safety guarantees:**
- `confirm_create: true` required to create — missing or `false` returns 400
- `confirm_execute: true` required to execute — missing or `false` returns 400
- `execution_mode: "configured"` returns `not_enabled`; real provider execution is not implemented in the dashboard flow
- Cancelled plans cannot be executed (400)
- Task summary is stored as SHA-256 hash only — raw text never persisted
- `prompt_execution: false` is always set in all responses
- Mock execution does not run provider adapters or CLI engines

### Dashboard UI (Module 5)

New **Execution Plans** section below the Matchmaker section:
- **Create Plan form**: textarea + `confirm_create` checkbox + Create Plan button
- **Saved Plans list**: shows status, strategy, task preview per plan
  - **Cancel** button (disabled for done/cancelled plans)
  - **Execute Mock** button + `confirm_execute` checkbox (only shown for `planned` plans)

### Cache / Status Integration (Module 6)
- `GET /api/status` now includes `mixed_mode.recent_plans_count` and `mixed_mode.running_plans_count`
- `POST /api/cache/refresh` clears the `mixed_plans` cache namespace

## Plan Lifecycle

```
planned → running → done
        ↘ cancelled
```

- `planned`: persisted, awaiting explicit execution
- `running`: execution started (mock: transitions immediately to `done`)
- `done`: execution complete
- `cancelled`: user-cancelled via cancel endpoint

## Mock vs Configured Execution

| `execution_mode` | Status | Behavior |
|------------------|--------|----------|
| `mock` | Implemented | Updates plan status `planned -> running -> done` locally. Does not run provider adapters. Does not run CLI engines. |
| `configured` | Not implemented | Always returns `not_enabled`. Real provider execution is not implemented in the dashboard flow. |

## Security Properties

- Raw task summaries are never stored in SQLite (hash only, preview capped at 120 chars)
- API key env vars never appear in plan responses
- All execution requires explicit double-confirm (create + execute)
- No partner jobs are run by default
- No shell execution from plan content
- No write-capable MCP tools added

## Tests

- 107 `cortex-storage` tests (6 new for MixedModePlanStore)
- 155 `cortex-cli` tests (12 new for plan API handlers)
- 50 frontend Vitest tests (5 new for mixed mode UI)

## Commits

| Hash | Message |
|------|---------|
| `86143bf` | feat: add mixed mode plan storage |
| `4ebdc77` | feat: add matchmaker create plan api |
| `a004b47` | feat: add mixed mode plan management ui |
| `d202345` | test: add mixed mode execution smoke coverage |
| `dbcf650` | docs: document phase 1.26 mixed mode execution mvp |
