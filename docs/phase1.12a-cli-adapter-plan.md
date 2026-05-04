# Phase 1.12A-QC Plan and Outcome: Safe CLI Engine Runtime

## Status

Phase 1.12A-QC is complete.

## Scope Completed

- Safe CLI runner behavior:
  - concurrent stdout/stderr drain to avoid pipe deadlock
  - timeout kill with explicit timeout status
  - capped output and stderr previews
  - full-stream stdout hash (`output_hash`) without persisting full output
- Working directory safety:
  - `project_root` canonicalization and directory validation
  - `project_root_only` requires a valid directory root
  - `safe_current_dir` accepts validated root or process cwd fallback
- CLI engine safe-mode config policy:
  - shell executables denied
  - write-capable flags denied by default
  - aider requires read-only args when enabled
  - unsafe enabled args require `CORTEX_ALLOW_UNSAFE_CLI_ENGINE_ARGS=true`
- Adapter context wiring:
  - `project_root` and `context_files` can be read from `ModelRequest.metadata`
- Runtime audit integration:
  - `cortex cli-engine run --engine-id <id> --text|--input-file ...`
  - audits success, unavailable, timeout, and error rows in `cli_engine_invocations`
  - stores input hash, output hash, capped previews only
- Optional real-engine smoke hardening:
  - still skips by default unless `CORTEX_ENABLE_CLI_ENGINE_SMOKE=true`
  - prompt execution requires explicit `CORTEX_CLI_ENGINE_ID`
  - prompt run uses explicit project root or temp directory
- MCP resource safety for CLI engine audit:
  - configured/audit resources remain read-only
  - preview fields are redacted and capped
  - unknown engine audit returns clean empty result

## Safety Guarantees

- CLI engines disabled by default
- no shell execution path enabled by config
- no write-capable CLI args allowed by default
- no raw prompt/output/stderr persisted in SQLite
- no CLI execution MCP tool introduced

## Operational Env Flags

- `CORTEX_ENABLE_CLI_ENGINES=true` to register enabled+available CLI engine adapters
- `CORTEX_ALLOW_UNSAFE_CLI_ENGINE_ARGS=true` to bypass unsafe enabled-arg hard failure (warning path)
- `CORTEX_ENABLE_CLI_ENGINE_SMOKE=true` to run optional CLI engine smoke script
- `CORTEX_RUN_CLI_ENGINE_PROMPT=true` to enable explicit single-engine prompt smoke
- `CORTEX_CLI_ENGINE_ID=<engine_id>` required for prompt smoke path

## Remaining Stubs

- Full scheduler-path CLI engine runtime auditing is still partial; `cli-engine run` is fully audited, while broader adapter-path audit unification remains follow-up work.
- Cross-platform policy parity for CLI engine readonly flags may need additional engine-specific hardening.

## Recommended Next Phase

- Phase 1.12B: Tauri Setup Wizard MVP
- Alternative: Phase 1.13 Real CLI Engine Validation
