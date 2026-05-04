# Cortex Partner Desktop Setup Wizard

This app is the Phase 1.15 setup wizard MVP.

## Scope

- Read-only setup diagnostics and status pages
- Provider and CLI engine inspection
- Validation summary viewing
- MCP config snippet generation

## Non-goals in MVP

- Full workflow UI
- Autonomous execution UI
- Real provider execution by default
- Real CLI engine prompt runs by default

## Local development

```bash
cd apps/desktop
npm install
npm run dev
```

## Build

```bash
cd apps/desktop
npm run build
```

## Optional desktop shell build

```bash
cd apps/desktop
npm run tauri dev
```

The desktop smoke script at `scripts/desktop-smoke.sh` is env-gated and skip-by-default.
