# Phase 1.24: Partner Benchmark UX

## Summary

Phase 1.24 adds benchmark-focused read and recommendation UX to the local dashboard API and browser UI. The implementation is intentionally deterministic and lightweight:

- It uses existing `partner_profiles` and `partner_scorecards`.
- It does not run benchmark jobs by default.
- It does not run provider completions by default.
- It does not run CLI prompt executions by default.
- It does not introduce LLM-as-judge.

## API Surface

### GET /api/benchmarks/partners

Returns compact benchmark summary rows per partner:

- `partner_id`
- `display_name`
- `provider_id`
- `model_id`
- `partner_kind`
- `latest_scorecard_source`
- `latest_scorecard_created_at`
- `overall_score`
- `role_scores` (`coding`, `tool_use`, `reasoning`, `safety`, `compactness`)
- `confidence` (`none`, `synthetic_only`, `arena_validated`, `mixed`)
- `recommended_use_cases`
- `warnings`

### GET /api/benchmarks/compare?task_role=...

Supported `task_role` values:

- `coding`
- `tool_use`
- `reasoning`
- `summarization`
- `safety`
- `cheap_routine`
- `mixed`

Returns deterministic comparison fields:

- `task_role`
- `top_partners`
- `comparison_table`
- `best_overall`
- `best_budget`
- `best_tool_user`
- `best_safe`
- `warnings`
- `explanation`

### POST /api/benchmarks/recommend

Input:

```json
{
  "task_summary": "...",
  "task_role_hint": "coding|tool_use|reasoning|summarization|safety|cheap_routine|mixed",
  "privacy_mode": "local_only|allow_cloud|any",
  "max_partners": 3
}
```

Returns:

- `classification`
- `selected_partners`
- `recommendation_reason`
- `fallback_message`
- `confidence`
- `warnings`

`task_summary` is redacted/capped in response preview paths. Raw prompt text is not echoed back.

## Confidence Policy

- `synthetic_dev` scorecards are development-only evidence.
- `arena_deterministic` scorecards are stronger deterministic benchmark evidence.
- No claims of LLM-judge-backed quality are made.

## Cache Behavior

- Benchmark endpoints cache under namespace `benchmark`.
- Memory TTL: 45s (`partners`, `compare`).
- SQLite KV snapshot cache is used for deterministic summary reuse.
- `POST /api/cache/refresh` clears `dashboard` and `benchmark` namespaces.

## Browser Dashboard UX

New `Benchmark / Partners` section includes:

1. Scoreboard
- Partner cards
- Overall and role scores
- Confidence badge
- Source badge (`synthetic_dev`, `arena_deterministic`, `unknown`)
- Recommended use cases

2. Compare
- Task role selector
- Compare action
- Ranking table and best-pick summary

3. Recommend
- Task summary input
- Role hint selector
- Privacy mode selector
- Max partners input
- Deterministic recommendation output

## Guardrails

- No benchmark execution by default.
- No provider completion execution by default.
- No CLI prompt execution by default.
- No LLM-as-judge.
- No secret values in API responses.
- No API key storage in SQLite.

## Verification Snapshot

- Rust API tests include benchmark empty state, confidence mapping, compare ranking, fallback handling, recommendation filtering, and redaction checks.
- Frontend tests include benchmark empty state rendering, malicious payload safety, compare rendering safety, recommendation secret non-disclosure, and local-only option visibility.
- Smoke scripts include benchmark endpoint checks and secret leak assertions.

## Next Phase

Priority-dependent next phase:

- Phase 1.25 LanceDB Semantic Memory Optional
- or Phase 1.25 Mixed Mode / Matchmaker UX
