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

## Phase 1.21-QC Safety Notes

- Dynamic API values render through safe DOM text paths (no dynamic innerHTML interpolation).
- Secret-like strings are redacted and long text is capped before display.
- Redaction and render safety are covered with lightweight Vitest + jsdom tests.
- Web smoke supports both skip-by-default mode and enabled mode execution.
