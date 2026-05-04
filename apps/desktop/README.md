# Desktop Setup Wizard

The desktop setup wizard is a read-only Tauri onboarding surface for cortex-partner.

## Local Commands

```bash
cd apps/desktop
npm ci
npm run typecheck
npm run build
npm run tauri:dev
```

## Desktop Smoke Gate

Desktop smoke stays skip-by-default and only runs when explicitly enabled:

```bash
export CORTEX_ENABLE_DESKTOP_SMOKE=true
./scripts/desktop-smoke.sh
```

If dependencies are missing, smoke can install with explicit opt-in:

```bash
export CORTEX_ENABLE_DESKTOP_SMOKE=true
export CORTEX_DESKTOP_SMOKE_INSTALL=true
./scripts/desktop-smoke.sh
```

## Desktop Package Smoke Gate

Desktop package smoke is also skip-by-default and only runs when enabled:

```bash
export CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true
./scripts/desktop-package-smoke.sh
```

When enabled:

- `npm ci` runs only if `CORTEX_DESKTOP_SMOKE_INSTALL=true` and deps are missing
- `npm run tauri:build` runs only if `CORTEX_DESKTOP_PACKAGE_BUILD=true`
- otherwise package build prints a clear skip message

## Safety Guarantees

- Read-only setup flow
- No raw API key values rendered in UI/backend output
- Provider status exposes only env variable name and present/missing status
- No real provider completion execution by default
- No CLI prompt execution by default
- Setup diagnostics export is JSON-only and secret-safe
