# Phase 1.15 - Tauri Setup Wizard MVP

## Objective

Deliver the first user-friendly desktop setup flow for cortex-partner without building the full workflow UI.

## Scope Completed

- Desktop scaffold in `apps/desktop` with Tauri backend and lightweight frontend
- Wizard pages:
  - Welcome
  - System Check
  - Providers
  - CLI Engines
  - MCP Setup
  - Safety
  - Finish
- Read-only backend commands for status/configuration inspection
- MCP config snippet generation for:
  - Claude Desktop style JSON
  - Generic MCP stdio JSON
- Manual safe setup actions:
  - Validate config
  - Probe CLI engines (probe/version only)
  - Refresh validation report

## Safety Guarantees

- Setup wizard is read-only
- No secret values displayed
- No API keys stored in SQLite
- No real provider completion execution by default
- No CLI engine prompt run by default
- No write-capable tools exposed in setup UI

## Smoke and Verification

- Added `scripts/desktop-smoke.sh`
- Script is env-gated:
  - default behavior: `SKIP: desktop smoke disabled`
  - opt-in with `CORTEX_ENABLE_DESKTOP_SMOKE=true`
- When enabled, script performs non-GUI checks:
  - install deps when needed
  - typecheck/build frontend
  - run `tauri info` when available

## Out of Scope in 1.15

- Full workflow orchestration UI
- Autonomous execution UI
- LLM-as-judge
- Playwright or tauri-mcp integration tests by default

## Next Recommended Phase

- `Phase 1.16 Setup Wizard QC + real packaging`

## Phase 1.15-QC Addendum (Safety + Build Hardening)

- Refactored backend into focused files:
  - `apps/desktop/src-tauri/src/commands.rs`
  - `apps/desktop/src-tauri/src/setup_status.rs`
  - `apps/desktop/src-tauri/src/snippets.rs`
  - `apps/desktop/src-tauri/src/security.rs`
- Kept `apps/desktop/src-tauri/src/main.rs` thin with command registration only
- Hardened executable discovery for setup status and snippet defaults:
  - Unix: regular file + executable bit required
  - Windows: regular file + executable extension semantics
  - Directories are always rejected
  - Canonical path returned when available
- Added backend/UI redaction helpers:
  - redact secret literals
  - cap warning/reason/message lengths
  - no raw env values rendered
- Desktop smoke dependency behavior hardened:
  - still skip-by-default unless `CORTEX_ENABLE_DESKTOP_SMOKE=true`
  - if `node_modules` is missing, install only when `CORTEX_DESKTOP_SMOKE_INSTALL=true`
  - otherwise fail with clear remediation instruction

## Phase 1.16 Addendum (Desktop Packaging + Setup Wizard QC)

- Added `scripts/desktop-package-smoke.sh` as env-gated package-readiness smoke
- Package smoke skips by default unless `CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true`
- Dependency install remains explicit and opt-in (`CORTEX_DESKTOP_SMOKE_INSTALL=true`)
- Actual package build execution remains optional and env-gated (`CORTEX_DESKTOP_PACKAGE_BUILD=true`)
- Added secret-safe diagnostics export (`export_setup_diagnostics`) to backend/UI
- Diagnostics export includes setup state sections and sanitized snippet shape metadata
- Pattern-based secret redaction now covers common token/key formats
- Bundle/signing/distribution remain future work unless package build path is explicitly enabled

## Next Recommended Phase

- `Phase 1.17 Setup Wizard UI Polish + Provider Onboarding Flow`
