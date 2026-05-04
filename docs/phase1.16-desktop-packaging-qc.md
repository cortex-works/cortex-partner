# Phase 1.16 - Desktop Packaging + Setup Wizard QC

## Objective

Harden desktop package readiness and setup wizard safety without introducing workflow execution UI.

## Delivered

- Added env-gated desktop package smoke script:
  - `scripts/desktop-package-smoke.sh`
- Default behavior is safe skip:
  - `SKIP: desktop package smoke disabled`
- If package smoke is enabled:
  - requires installed dependencies
  - runs `npm ci` only when `CORTEX_DESKTOP_SMOKE_INSTALL=true`
  - runs `npm run typecheck`
  - runs `npm run build`
  - runs `npm run tauri:build` only when `CORTEX_DESKTOP_PACKAGE_BUILD=true`
  - otherwise prints a clear skip for package build

## Setup Wizard QC Additions

- Added backend + UI diagnostics export:
  - command: `export_setup_diagnostics`
  - UI actions: export/copy/download diagnostics JSON
- Diagnostics payload includes:
  - system status
  - config status
  - provider summary
  - CLI engine summary
  - validation summary
  - MCP resources
  - MCP snippet shape metadata
  - timestamp
  - app version

## Safety Guarantees

- Setup wizard remains read-only
- Diagnostics output is JSON-only and secret-safe
- No API key values or raw env values are exposed
- Provider status exposes env variable name + present/missing only
- No provider completion execution by default
- No CLI prompt execution by default
- No API keys stored in SQLite

## Redaction Hardening

Pattern-based redaction now covers common secret-like values, including:

- `sk-...`
- `ghp_...`
- `github_pat_...`
- `AIza...`
- `xoxb-...`
- bearer tokens
- uppercase `KEY=longvalue` style patterns

## Packaging Scope Notes

- Bundle/signing/distribution automation is still future work unless package build is explicitly enabled for smoke.
- Desktop package build is not required in default cargo test paths.

## Next Recommended Phase

- `Phase 1.17 Setup Wizard UI Polish + Provider Onboarding Flow`
