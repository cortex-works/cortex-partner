# Desktop Setup Wizard

The desktop setup wizard is a read-only Tauri onboarding surface for cortex-partner.

Status: experimental/frozen track after Phase 1.19 browser-first pivot. Keep existing functionality stable, but do not expand desktop packaging/automation in active roadmap phases. Existing Tauri code remains available for possible future reuse.

Phase 1.18 is complete with:

- frontend unit-test harness (Vitest)
- progress model test coverage
- redaction/escaping helper test coverage
- snippet/copy helper test coverage
- static safety scanner wired into `npm run check`
- release matrix config (`release-matrix.json`)
- optional release manifest tooling (`scripts/desktop-release-manifest.sh`)
- optional checksum tooling (`scripts/checksum-artifacts.sh`)
- manual-only release smoke workflow skeleton (`.github/workflows/desktop-release-smoke.yml`)
- no provider completions by default
- no CLI prompt execution by default

## Local Commands

```bash
cd apps/desktop
npm ci
npm run check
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

## Test Coverage

- `npm run test` covers pure helper logic and setup progress evaluation
- `npm run static-safety` enforces desktop source/dist safety checks
- `npm run check` runs `typecheck`, `test`, `build`, and `static-safety`

## Release Matrix Tooling (Manual)

- `apps/desktop/release-matrix.json` documents per-platform packaging targets and prerequisites
- `./scripts/desktop-release-manifest.sh` generates a local JSON artifact manifest when enabled
- `./scripts/checksum-artifacts.sh` emits deterministic `SHA256SUMS` from selected artifacts
- Packaging build remains env-gated and skip-by-default
- Signing/notarization remain future work

This track is frozen while active roadmap moves to browser-first local Web Dashboard.

No additional desktop packaging, signing, notarization, installer, Playwright, or `tauri-mcp` work should be done in the active prototype scope.

Planned browser-local serve command shape (future phase):

```bash
cortex dashboard serve --host 127.0.0.1 --port 8787
```
