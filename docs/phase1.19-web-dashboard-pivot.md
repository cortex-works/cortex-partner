# Phase 1.19 — Web Dashboard Pivot

## Summary

Phase 1.19 is a strategy pivot from desktop-first Tauri packaging to a browser-first local Web Dashboard.

This phase is roadmap and cleanup only.
No Web UI implementation is added here.

## Architecture Direction

Browser UI will talk to a local Rust backend over localhost HTTP.

Planned serve command shape for upcoming implementation:

```bash
cortex dashboard serve --host 127.0.0.1 --port 8787
```

## Frozen / Deprecated Direction (Keep Existing Code, No Expansion)

- Tauri desktop packaging and release matrix work
- Desktop installer/signing/notarization track
- GitHub Actions release automation track
- Playwright / tauri-mcp test track
- Heavy release automation in prototype phases

## Active Roadmap

- Phase 1.19 Web Dashboard Pivot
- Phase 1.20 Local HTTP API MVP
- Phase 1.21 Browser Dashboard MVP
- Phase 1.22 Provider/CLI Engine Setup Flow
- Phase 1.23 Partner Benchmark UX
- Phase 1.24 Mixed Mode / Matchmaker UX
- Phase 1.25 Final QC / Production Prep

## Prototype Guardrails

- No GitHub Actions rollout in active prototype scope
- No CI/CD rollout in active prototype scope
- No desktop packaging in active prototype scope
- No real provider completion execution by default
- No real CLI prompt execution by default
- No secrets in UI
- Minimal QA during prototype phases
- Final QC deferred to Phase 1.25 before production

## Notes

Existing desktop/Tauri code remains available as experimental/frozen reference and should not be deleted in this phase.
