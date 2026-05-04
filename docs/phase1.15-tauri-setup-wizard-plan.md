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
