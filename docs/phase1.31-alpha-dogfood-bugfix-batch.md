# Phase 1.31 — Alpha Dogfood Bugfix Batch

## Scope

This phase is a dogfood bugfix batch only.

- No major feature expansion
- Mock-only execution preserved
- Real provider execution not implemented
- CLI prompt execution not implemented
- LanceDB semantic memory remains optional future post-alpha work
- Desktop/Tauri remains frozen
- No CI/CD rollout in this phase

## What Was Consolidated

- CLI alpha output clarity and next-step guidance
- API consistency for latest alpha plan reporting and cache invalidation after alpha seed/clear
- Dashboard alpha UX clarity for mock-only and synthetic warnings
- Benchmark/matchmaker coherence for cheap-routine and safety task summaries
- Alpha smoke script reliability and actionable messages
- Security/truthfulness wording cleanup in docs and smoke checks

## Safe Local Run Command

```bash
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 8787
```

## Safe Demo Flow

1. `cortex alpha status`
2. `cortex alpha doctor`
3. `cortex alpha seed-demo-data`
4. Open dashboard at `http://127.0.0.1:8787`
5. Alpha Demo panel: Preview -> Create Mock Plan -> Execute Mock Plan -> Export Alpha Report
6. `cortex alpha clear-demo-data`

## Reporting Issues Safely

- Include only safe previews, hashes, plan IDs, and status values.
- Do not include secrets, API keys, or private prompt text.
- Confirm outputs do not contain `SECRET_SHOULD_NOT_APPEAR` or token-like values before sharing logs.

## Recommended Next Step

Run at least one manual local dogfood pass before starting any new feature module.
