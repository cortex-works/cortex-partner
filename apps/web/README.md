# Browser Dashboard (MVP)

This app is a lightweight browser dashboard for the local Cortex server.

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

## Phase 1.21-QC Safety Notes

- Dynamic API values render through safe DOM text paths (no dynamic innerHTML interpolation).
- Secret-like strings are redacted and long text is capped before display.
- Redaction and render safety are covered with lightweight Vitest + jsdom tests.
- Web smoke supports both skip-by-default mode and enabled mode execution.
