# Phase 1.14 - Live CLI Engine Validation QC

## Objective

Add durable, truth-preserving live validation reporting for CLI engines while keeping default paths safe and skip-by-default.

## Delivered

- Added validation model in core:
  - `CliEngineValidationLevel`
  - `CliEngineValidationStatus`
  - `classify_validation_level(...)`
- Added durable validation store in SQLite:
  - `cli_engine_validations` table
  - insert/latest/list APIs
- Added CLI command:
  - `cortex cli-engine validate --engine-id <id> [--prompt] [--project-root <path>] [--timeout-ms <ms>]`
- Added CLI report command:
  - `cortex cli-engine validation-report [--engine-id <id>] [--limit <n>]`
- Added MCP resources:
  - `cortex://cli-engines/validation/recent`
  - `cortex://cli-engines/validation/<engine_id>`
- Updated smoke scripts:
  - `scripts/cli-engine-smoke.sh` now enforces stricter prompt-run guardrails and checks persisted validation output.
  - `scripts/cli-smoke.sh` now exercises `cli-engine validation-report`.

## Live Validation Truth Policy

- Do not claim an engine is live prompt-validated unless both are true:
  - the executable is present and probe reports available
  - prompt smoke was explicitly executed for that same engine
- Do not claim mutation-guard validation unless prompt validation ran with mutation checks enabled on a clean root.
- If an engine is missing, report `not_installed` or `probe_only` as applicable; do not elevate status.

## Safety Guardrails

- Default behavior remains skip-by-default for real prompt smoke.
- Prompt smoke now requires explicit `CORTEX_CLI_ENGINE_ID`.
- Missing project root falls back to an isolated temp root with warning.
- Non-temp project roots must be clean git working trees before prompt validation.
- Mutation checks are mandatory in the prompt-validation path and fail unless explicitly overridden.

## Follow-on Status

- `Phase 1.15 Tauri Setup Wizard MVP` is now complete.
- Next recommended phase: `Phase 1.16 Setup Wizard QC + real packaging`.
