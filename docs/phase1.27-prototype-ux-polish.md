# Phase 1.27 — Prototype UX Polish + Guided Demo Flow

## Status: Complete

## Objective

Polish the browser dashboard UX so a new user can orient quickly, understand what
is configured, and walk through the benchmark/matchmaker flow safely without any
real provider calls.

## What was added

### Getting Started guide (6-step cards)
A persistent section at the top of the dashboard walks the user through the six
key actions in order:

1. Check Setup — reflects live `actions_required` count from `/api/setup/providers`
2. Benchmark Partners — marks ready when at least one partner is registered
3. Matchmaker Preview — marks ready after the user clicks Preview Plan
4. Create Plan — marks ready after the user persists a plan with the confirm checkbox
5. Execute Mock — marks ready after the user runs mock execution on a plan
6. Read Prototype Status — always available; links to the status summary section

Steps 3–5 use in-memory `FlowState` tracking (no persistence, resets on reload).

### Prototype Status summary
A concise feature-status list with ten items clarifies what the prototype supports
today versus what is planned or not enabled:

- Real Provider Execution: not implemented in dashboard flow
- CLI Prompt Execution: not enabled (no shell execution from UI)
- LanceDB: optional future (not in Phase 1)
- Mock execution: ready
- Matchmaker preview: ready
- Plan persistence: ready
- Benchmark scoreboard: ready
- Provider setup flow: ready
- Cache layer: ready
- Partner profiles: ready

### Improved empty states
Empty-state messages now include actionable hints:

- No providers → "Check your provider config file or set an API key env var"
- No partners → "Add partner profiles to see the benchmark scoreboard"
- No plans → "Use the Create Execution Plan form above"
- No CLI engines → "Install a CLI engine"

### Sample tasks in matchmaker form
Four sample task buttons (Summarize document, Debug Python function, Write unit
tests, Compare two approaches) let users try the matchmaker with one click.
Clicking fills the task summary textarea without auto-submitting. No secrets
appear in any button label.

### Flow completion indicators
`FlowState` is created in `refreshDashboard` and threaded through `onPreviewSuccess`,
`onCreatePlan`, and `onMockExecuted` callbacks. Completing each action causes a live
re-render of the Getting Started section to mark that step ready.

## What is still not implemented

- Real provider execution (requires opt-in env var; API layer exists but UI uses mock)
- CLI prompt execution (no shell execution from any UI surface)
- LanceDB (deferred to a future phase)
- Persistent flow state (FlowState resets on page reload)
- CI/CD or GitHub Actions

## Guardrails preserved

- No "Execute Real" button anywhere in the UI
- Execution mode hardcoded to `"mock"` in all plan execute calls
- No secrets surfaced in previews, plans, or button text
- Configured execution mode returns `not_enabled`; real execution is not implemented in the dashboard flow
- All 68 frontend tests pass; all 508 Rust tests pass

## Test count

| Module | Tests added | Cumulative |
|--------|-------------|-----------|
| Baseline | 48 | 48 |
| M1 Getting Started | +5 | 53 |
| M2 Prototype Status | +5 | 58 |
| M3 Improved empty states | +3 | 61 |
| M4 Sample tasks | +3 | 64 |
| M5 Flow indicators | +4 | 68 |

## Local commits

- `b5824d2` feat: add guided getting started flow
- `ffc1b0c` feat: add prototype status summary
- `cce71c7` feat: improve dashboard empty states
- `8070883` feat: add matchmaker sample tasks
- `bb38236` feat: add flow completion indicators to getting started guide

## Next recommended phase

Phase 1.28 — Final Prototype QC / Alpha Prep
