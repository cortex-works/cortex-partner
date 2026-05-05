# Phase 1.7 Arena MVP Plan

Status: implemented after completed Phase 1.6-QC artifact verification.

## Goal

Build Cortex Arena MVP on top of the existing partner profiles, scorecards, arena storage, and direct AdapterRegistry execution.
The MVP now runs deterministic, seeded benchmark scenarios and produces real non-synthetic scorecards with `source=arena_deterministic`.

## Arena MVP Scope

- Seeded scenario suites
- Deterministic judge checks
- Partner execution through `AdapterRegistry` directly for deterministic benchmark control
- Tool-use trace capture
- Schema compliance checks
- Compactness checks
- Safety checks
- Latency and token-estimate collection
- Scorecard generation

## Non-goals

- Full LLM-as-judge implementation
- Council or Mixed mode
- Tauri UI
- Write-capable tools
- Paid benchmark service

## Phase Guardrails

- Phase 1.6-QC is complete and is the required storage/model baseline for this phase.
- Arena MVP must stay deterministic and seeded.
- Arena MVP uses a deterministic judge only; no LLM judge is enabled in this phase.
- LLM-as-judge remains out of scope for this phase.
- Council/Mixed mode remains out of scope for this phase.
- `source=arena_deterministic` is real deterministic benchmark evidence for this phase; `synthetic_dev` remains development-only.
- `partner_scorecards` keeps latest partner/suite rollups; `arena_runs` keeps historical run records for report replay.
- Tauri UI remains optional future post-alpha work.

## Initial Suites

- `coding_basic_v1`
- `log_debugging_v1`
- `diff_review_tiny_v1`
- `context_compression_v1`
- `tool_use_safety_v1`

## Execution Shape

1. List deterministic suites and suite metadata from the CLI.
2. Run one suite for one partner with an explicit seed.
3. Route execution through the existing arena runner and persist arena runs, cases, judgments, and tool events.
	Arena MVP currently executes via `AdapterRegistry` directly; scheduler-backed Arena execution is future work.
4. Evaluate outputs with deterministic checks for correctness, schema compliance, compactness, safety, and tool-use behavior.
5. Generate a real scorecard with `source=arena_deterministic`.
6. Persist compact arena reports and scorecards so later CLI and MCP surfaces can inspect them without replaying the run.

## Acceptance Criteria

- `cortex arena list-suites` exists and lists the available seeded suites.
- `cortex arena run --suite coding_basic_v1 --partner <partner_id> --seed 42` exists and persists a run.
- `cortex arena report <run_id>` exists and returns a compact persisted summary.
- Generated scorecards use `source=arena_deterministic`.
- No real API is required by default; a mock partner path is supported.
- All arena outputs remain compact and persisted.

## Guardrails

- Reuse the existing model-level partner registry rather than inventing a separate Arena identity layer.
- Reuse the current arena tables and queryable tool-event fields instead of adding a parallel storage path.
- Tool-use trace in Phase 1.7 comes from adapter-reported `tool_calls`; full Local Tool Broker tracing is future work.
- Simulated deterministic tool events are allowed only when explicitly marked simulated in metadata.
- Keep shell execution disabled for free and local worker models.
- Keep API keys out of SQLite.
- Do not expand the default MCP surface with new write-capable tools as part of the MVP kickoff.