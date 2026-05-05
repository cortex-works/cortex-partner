# Phase 1.25: Mixed Mode / Matchmaker UX

## Summary

Phase 1.25 adds a dry-run matchmaker plan preview endpoint and browser UI section. The implementation is deterministic and preview-only:

- It uses existing `partner_profiles` and `partner_scorecards` from the benchmark layer.
- It does not execute provider completions by default.
- It does not execute CLI prompt executions by default.
- It does not persist plan results.
- All task summaries are redacted and capped before being returned in responses.

## API Surface

### POST /api/matchmaker/plan

Accepts a JSON body with:

- `task_summary` (string, required) — redacted and capped in all responses
- `mode` (string, optional) — `"auto"` | `"mixed"` | `"manual"`, default `"auto"`
- `privacy_mode` (string, optional) — `"local_only"` | `"allow_cloud"` | `"any"`, default `"any"`
- `max_partners` (number, optional) — 1–5, default 3
- `prefer_cheap` (bool, optional) — prefer budget workers
- `require_tools` (bool, optional) — hint for tool-calling partner selection

Returns:

- `dry_run: true` — always
- `prompt_execution: false` — always
- `plan_id: null` — no persistence
- `strategy` — one of `fallback`, `local_only`, `cheap_routine`, `specialist_split`, `two_partner_review`, `single_partner`
- `task_classification` — `{ role, complexity, confidence, signals }`
- `selected_partners` — array of `{ partner_id, display_name, role, reason, confidence, expected_strengths, warnings }`
- `rejected_partners` — array of `{ partner_id, reason }` (privacy-filtered)
- `execution_plan` — `{ steps, parallelizable, requires_frontier_synthesis, estimated_token_saving }`
- `warnings` — global plan warnings
- `task_summary_preview` — redacted/capped preview of the input summary

## Strategy Logic

| Condition | Strategy |
|---|---|
| No partners available | `fallback` |
| `privacy_mode == "local_only"` | `local_only` |
| `prefer_cheap == true` | `cheap_routine` |
| `task_role == "tool_use"` or `"safety"` | `specialist_split` |
| mode `"mixed"` with ≥2 partners | `specialist_split` |
| ≥2 partners | `two_partner_review` |
| else | `single_partner` |

## Caching

- Plans are cached under namespace `matchmaker` with a 30-second TTL.
- Cache key is derived from a SHA-256 hash of all request parameters.
- `POST /api/cache/refresh` clears the `matchmaker` namespace (alongside `dashboard` and `benchmark`).

## Browser UX

The Mixed Mode / Matchmaker section in the dashboard provides:

- Task summary textarea (no secrets guidance)
- Mode selector (auto/mixed/manual)
- Privacy mode selector (local_only/allow_cloud/any)
- Max partners number input
- Prefer cheap checkbox
- Require tools checkbox
- "Preview Plan" button — no Execute button
- Result area showing strategy badge, task classification, selected partner cards with role/reason/confidence/warnings, execution plan steps, estimated token saving hint
- Persistent "dry_run / preview only" notice

## Security

- Task summaries are redacted and capped server-side before appearing in any response field.
- No API keys are returned or cached.
- No raw prompts or outputs are returned or cached.
- `prompt_execution: false` is always set in responses.

## Test Coverage

- 9 new Rust integration tests in `cortex-cli/src/dashboard_api/mod.rs`
- 6 new frontend tests in `apps/web/src/dashboard_ui.test.ts`
- 2 new smoke assertions in `scripts/dashboard-smoke.sh`
- 1 new marker check in `scripts/web-dashboard-smoke.sh`

## Route Count

Total registered routes after Phase 1.25: **22**
