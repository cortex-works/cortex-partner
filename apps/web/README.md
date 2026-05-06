# Browser Dashboard (phase 1.34)

This app is a lightweight browser dashboard for the local Cortex server.

Tested via Playwright MCP browser automation: Run Safe Demo, manual steps, report export, error recovery, localStorage safety — all pass.

## Development

```bash
npm install
npm run dev
```

## Checks

```bash
npm run check
```

## Tests

```bash
npm run test
```

## Build

```bash
npm run build
```

The dashboard consumes local API routes under `/api/*` from `cortex dashboard serve`.

## Phase 1.24 Benchmark UX Notes

- New dashboard section: `Benchmark / Partners`.
- Scoreboard reads `/api/benchmarks/partners` (summary only).
- Compare uses `/api/benchmarks/compare` with deterministic role selection.
- Recommend uses `/api/benchmarks/recommend` with privacy filter and partner cap.
- No provider completion execution or CLI prompt execution is triggered by benchmark UI actions.
- Benchmark UI uses safe render helpers (text-only dynamic rendering).

## Phase 1.25-QC Matchmaker UX Notes

- Mixed Mode / Matchmaker section remains preview-only.
- Primary action is `Preview Plan`; no execute action is exposed.
- Label shown in UI: `Preview only - no partner jobs executed.`
- UI now renders selected partner role/reason/confidence/expected strengths/warnings.
- UI renders rejected partners with rejection category and reason.
- Fallback message is shown when no eligible partners are selected.
- Privacy and require_tools/prefer_cheap tradeoff guidance is shown inline.
- Matchmaker rendering uses safe text paths (no dynamic unsafe HTML injection).

## Phase 1.26 Mixed Mode Plan Persistence + Mock Execution MVP Notes

- New dashboard section: `Execution Plans`.
- Create Plan form: task summary textarea + `Confirm create` checkbox + Create Plan button.
- Saved Plans list shows plan status, strategy, and task preview per row.
- Cancel button is available for `planned` and `running` plans.
- Execute Mock button is only shown for `planned` plans and requires a `Confirm execute` checkbox.
- Mock execution does not run provider adapters or CLI engines.
- Mock execution updates plan status locally: `planned -> running -> done`.
- Real provider execution is not implemented in the dashboard flow; alpha panels stay `mock_only`.
- Plan rendering uses safe text paths (no dynamic unsafe HTML injection).
- No plan execution occurs by default; all execution is explicit and manual.

## Phase 1.27 Prototype UX Polish Notes

- Getting Started guide: 6-step card list showing setup/benchmark/preview/create/execute/status steps.
- Steps 1–2 reflect live API state; steps 3–5 reflect in-memory FlowState (resets on reload).
- Prototype Status summary: 10-item feature list showing which features are ready, not enabled, or optional future.
- Mock-only mode — no real provider calls and no CLI prompt execution; `execution_mode` remains `"mock_only"`.
- Sample tasks: 4 preset buttons fill the matchmaker textarea without auto-submitting.
- Improved empty states include actionable hints for providers, partners, plans, and CLI engines.
- Alpha Demo panel supports Seed/Clear, Preview, Create Mock Plan, Execute Mock Plan, and Export Alpha Report.
- Next phase: 1.28 Final Prototype QC / Alpha Prep.

## Phase 1.21-QC Safety Notes

- Dynamic API values render through safe DOM text paths (no dynamic innerHTML interpolation).
- Secret-like strings are redacted and long text is capped before display.
- Redaction and render safety are covered with lightweight Vitest + jsdom tests.
- Web smoke supports both skip-by-default mode and enabled mode execution.
