# Phase 1.25-QC: Matchmaker Strategy + Privacy Guardrails

## Summary

Phase 1.25 delivered the dry-run matchmaker plan preview endpoint and browser UI section. Phase 1.25-QC hardens that surface with deterministic strategy priority, stronger privacy filtering/rejections, and cache safety checks while remaining preview-only:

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
- `rejected_partners` — array of `{ partner_id, reason, category }`
- `fallback_message` — string when strategy falls back with no selected partners
- `execution_plan` — `{ steps, parallelizable, requires_frontier_synthesis, estimated_token_saving }`
- `warnings` — global plan warnings
- `task_summary_preview` — redacted/capped preview of the input summary

## Strategy Logic

| Condition | Strategy |
|---|---|
| No eligible partners | `fallback` |
| `privacy_mode == "local_only"` with no local partner | `fallback` + warning |
| `require_tools == true` | prioritize `tool_specialist` / `specialist_split` |
| safety/privacy-sensitive task | `safety_checker` / `specialist_split` |
| `prefer_cheap == true` and cheap candidate exists | `cheap_routine` |
| mode `"mixed"` with ≥2 partners | `specialist_split` |
| coding/reasoning with ≥2 partners | `two_partner_review` |
| otherwise | `single_partner` |

Rejection categories in QC:

- `privacy`
- `disabled`
- `insufficient_score`
- `lower_ranked`
- `unsupported`
- `unknown`

## Caching

- Plans are cached under namespace `matchmaker` with a 30-second TTL.
- Cache key is derived from a SHA-256 hash of all request parameters and never stores raw task summary text.
- `POST /api/cache/refresh` clears the `matchmaker` namespace (alongside `dashboard` and `benchmark`).
- Cache safety tests verify cached matchmaker payloads contain no secret-like values (`SECRET_SHOULD_NOT_APPEAR`, `sk-`, `ghp_`, `AIza`).

## Browser UX

The Mixed Mode / Matchmaker section in the dashboard provides:

- Task summary textarea (no secrets guidance)
- Mode selector (auto/mixed/manual)
- Privacy mode selector (local_only/allow_cloud/any)
- Max partners number input
- Prefer cheap checkbox
- Require tools checkbox
- "Preview Plan" button — no Execute button
- Persistent preview label: "Preview only - no partner jobs executed."
- Privacy guidance and require_tools/prefer_cheap tradeoff guidance
- Result area showing strategy badge, task classification, selected partner cards with role/reason/confidence/expected strengths/warnings, rejected partners with category+reason, execution plan steps, estimated token saving hint
- Fallback message rendering when no partner is selected

## Security

- Task summaries are redacted and capped server-side before appearing in any response field.
- No API keys are returned or cached.
- No raw prompts or outputs are returned or cached.
- `prompt_execution: false` is always set in responses.

## Test Coverage

- 18+ Rust integration tests around matchmaker behavior/caching in `cortex-cli/src/dashboard_api/mod.rs`
- 8+ frontend matchmaker tests in `apps/web/src/dashboard_ui.test.ts`
- strengthened matchmaker smoke assertions in `scripts/dashboard-smoke.sh`
- strengthened marker checks in `scripts/web-dashboard-smoke.sh`

## Route Count

Total registered routes after Phase 1.25-QC: **22**
