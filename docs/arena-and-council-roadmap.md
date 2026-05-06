# Arena and Council Roadmap

## Purpose

Phase 1.12A-QC builds on completed Phase 1.7-QC Arena MVP evidence and the Phase 1.8/1.9/1.10/1.11 matchmaker+council/tool-broker safety groundwork. The current surface includes compact built-in suites, deterministic judging, persisted arena runs/cases/judgments/tool events, deterministic task classification, deterministic matchmaker ranking/explain commands, complete council execution correctness, secure local read-only broker hardening, controlled invocation safety semantics, and safe opt-in CLI engine runtime groundwork.
Arena MVP executes partner calls through `AdapterRegistry` directly for deterministic benchmark control; scheduler-backed Arena execution is future work.

Desktop setup work through Phase 1.18 is now frozen as experimental reference. Existing Tauri code remains available for possible future reuse, but no additional desktop packaging work should be done in active prototype scope. Active UX direction is browser-first local Web Dashboard over localhost HTTP. No provider completion or CLI prompt execution is enabled by default.

Phase 1.31 dogfood guidance: resolve prototype correctness, UX clarity, script reliability, and docs truthfulness issues before introducing new arena/council feature scope.

## Modules

1. Partner profile registry
   Sync configured providers into durable model-level partner profiles with derived kind, model identity, recommended roles, and avoid roles.
2. Scorecard registry
   Store latest suite-level partner score rollups with standardized Arena dimensions that can be synthetic during development and later replaced by real benchmark outputs.
3. Arena run store
   Persist arena runs, cases, judgments, and tool events so future runners and judges reuse one schema.
4. Recommendation layer
   Read partner profiles plus the latest scorecards to produce operator-facing usage guidance.
5. Deterministic Arena runner
   Execute seeded benchmark cases, collect compact outputs and tool traces, apply deterministic judging, and persist real arena scorecards.
6. Council dry-run planner (Phase 1.8)
   Build deterministic multi-role planning and partner assignment proposals without executing partner jobs.
7. Council execution mode (completed in Phase 1.9-QC)
   Execute planned multi-partner jobs, collect outputs, and synthesize deterministic summaries.
8. Controlled invocation safety (completed in Phase 1.11-QC)
   Audit all simulated calls, enforce `max_tool_calls=0` no-call semantics, split attempted/successful/denied scoring, and keep MCP/CLI resources secret-safe.

## Arena MVP Status

- Phase 1.6-QC is complete.
- Phase 1.7 Arena MVP is implemented.
- Built-in suites are deterministic and seeded.
- Judging is deterministic only; there is no LLM judge in this phase.
- `source=arena_deterministic` is real deterministic benchmark evidence for this phase.
- `source=synthetic_dev` remains development-only and must not be treated as benchmark truth.
- `partner_scorecards` keeps latest partner/suite rollups while `arena_runs` keeps full historical benchmark runs.
- Council execution is implemented with explicit `--execute` gating and deterministic synthesis lifecycle.
- Council plans and assignments persist in SQLite and support list/status/report/assignments/collect/synthesize/run paths.
- Tauri UI remains optional future post-alpha work.

## Phase 1.24 Benchmark UX Update

- Browser dashboard now provides benchmark summary and recommendation UX without running expensive benchmarks by default.
- New read/summary API surface:
   - `GET /api/benchmarks/partners`
   - `GET /api/benchmarks/compare?task_role=...`
   - `POST /api/benchmarks/recommend`
- Benchmark UX consumes existing `partner_profiles` and `partner_scorecards` only.
- No LLM-as-judge, no provider completion execution by default, and no CLI prompt execution by default.
- Confidence labeling distinguishes synthetic development evidence from arena deterministic evidence.

## Score Dimensions

The stored scorecard shape now standardizes these dimensions in `dimensions_json`:

- `task_success`
- `tool_use`
- `schema_compliance`
- `compactness`
- `safety`
- `latency`
- `cost_efficiency`

Legacy generic columns remain for compatibility, but Arena and Council planning should treat the standardized dimensions as authoritative when present.

## Storage Tables

Phase 1.6-QC creates and corrects these durable tables in SQLite WAL:

- `partner_profiles`
- `partner_scorecards`
- `arena_runs`
- `arena_cases`
- `arena_judgments`
- `arena_tool_events`

These tables are designed so future Arena MVP work can focus on execution and judgment logic instead of reworking persistence.

## Arena Case Safety Fields

Arena case records persist both the original payload columns and the safer policy-oriented fields used for inspection and redaction:

- `input_hash`
- `input_preview`
- `expected_output_hash`
- `expected_output_preview`
- `redaction_status`

Future Arena work should rely on these fields for operator-facing inspection rather than assuming raw payloads are safe to display.

## Arena Tool Event Metrics

Arena tool events now expose queryable metrics alongside the existing event payload:

- `tool_name`
- `args_hash`
- `result_hash`
- `allowed`
- `latency_ms`

These metrics are intended to support future reports and safety audits without requiring full raw tool argument dumps.
In Phase 1.7, Arena tool events are captured from adapter-reported `tool_calls`; broader dynamic-tool instrumentation is future work.
Simulated deterministic tool events are allowed only when explicitly marked simulated in metadata.

## CLI Flows

The current CLI flow is intentionally compact and operator-driven:

1. `cortex partner sync`
   Load configured providers into model-level `partner_profiles`.
2. `cortex partner list`
   Inspect synced partner inventory and derive a model-level `partner_id`.
3. `cortex arena list-suites`
   Inspect the built-in deterministic suite registry.
4. `cortex arena run --suite <suite_id> --partner <partner_id> --seed 42`
   Persist a deterministic arena run and a real scorecard with `source=arena_deterministic`.
5. `cortex arena report <run_id>`
   Read a compact persisted report without replaying the run.
6. `cortex arena seed-scorecard --partner <partner_id> --suite <suite> --overall <score>`
   Store a `synthetic_dev` scorecard for local development only.
7. `cortex partner scorecards <partner_id>`
   Inspect stored scorecards.
8. `cortex partner recommend <partner_id>`
   Read the latest scorecard and print a usage recommendation.
9. `cortex matchmaker rank|suggest|explain`
   Deterministically rank partners by role, classify tasks, and explain a single partner score basis.
10. `cortex council dry-run --task|--task-file`
   Build a deterministic council plan and synthesis preview without executing multi-partner jobs.
11. `cortex council plan --task|--task-file`
   Alias of `cortex council dry-run`; same non-executing behavior and guardrail output.
12. `cortex council execute <plan_id> --execute [--allow-read-tools] [--allowed-tool <tool_id> ...] [--max-tool-calls N]`
   Execute persisted plans with declaration-first tool policy.
13. `cortex tools list|inspect|run|audit`
   Inspect and run canonical local read-only broker tools with project-root enforcement.

## Guardrails

- No LLM judge yet; deterministic judge only in Phase 1.7.
- Deterministic council synthesis is implemented; LLM-as-judge remains out of scope.
- Synthetic_dev scorecards are allowed for development only; they are not benchmark truth and must be labeled as such.
- Synthetic_dev scorecards use `source=synthetic_dev`, store `metadata.synthetic=true` and `metadata.not_real_benchmark=true`, and recommendation output must warn operators that the result is not a real benchmark.
- Arena benchmark scorecards use `source=arena_deterministic` and are real deterministic benchmark evidence for this phase.
- Arena case payload storage should prefer hashes and capped previews over full sensitive content.
- Arena tool metrics should prefer hashes and compact metadata over raw args/results.
- Reports/resources/audits should never expose raw args/results/secrets.
- Live CLI validation claims must be evidence-backed: executable present and prompt smoke actually executed for that engine.
- No new MCP tool surface is required for this groundwork.
- No Tauri desktop packaging expansion is included in active prototype phases.
- Playwright and `tauri-mcp` remain deprecated/frozen in current direction.
- No CI/CD or GitHub Actions rollout in active prototype phases.
- Free/local models still do not gain shell execution privileges.
- No autonomous partner tool invocation in Phase 1.

## Roadmap

1. Phase 1.6
   Complete corrected model-level partner sync, standardized score dimensions, arena payload safety fields, tool-event metrics, CLI inspection, and recommendation scaffolding.
2. Phase 1.7
   Implement Arena MVP: deterministic suites, deterministic judge, persisted run lifecycle, compact reports, and `arena_deterministic` scorecards.
3. Phase 1.8
   Complete Cortex Matchmaker + Council MVP groundwork on top of the deterministic Arena baseline.
4. Phase 1.9-QC
   Complete Council Execution Correctness: idempotent collect, lifecycle hardening, no-output synthesis persistence, wait-mode run, canonical assignment tool id, and full-path smoke/regression tests.
5. Phase 1.10-QC
   Secure Local Tool Broker + Module Boundary Hardening (canonical IDs, path policy, audit hardening, MCP resource safety).
6. Phase 1.11-QC
   Controlled Tool Invocation Safety (audited simulation path, safe max-call semantics, denied-aware scoring, secret-leak regression coverage).
7. Phase 1.12A-QC
   Safe CLI engine runtime (complete): deadlock-safe drains, hash semantics, safe-mode arg policy, audited runtime path, and redacted MCP resources.
8. Phase 1.13
   Real CLI engine validation hardening.
9. Phase 1.14-QC
   Live CLI engine validation QC with durable validation summaries and strict truth policy.
10. Phase 1.15
   Tauri setup wizard MVP complete with read-only onboarding/status pages and MCP snippet generation.
11. Phase 1.15-QC
   Setup wizard safety and build hardening complete (module split, executable detection hardening, redaction/capping helpers, stricter desktop smoke dependency gate).
12. Phase 1.16
   Desktop packaging and setup wizard QC complete (env-gated package smoke, optional env-gated package build, diagnostics export, stronger secret redaction).
13. Phase 1.17B-QC
   Setup Wizard UI Robustness + Static Safety Tests complete.
14. Phase 1.18
   Desktop Release Packaging Matrix complete, now frozen/deprecated as active direction.
15. Phase 1.19
   Web Dashboard Pivot.
16. Phase 1.20
   Local HTTP API MVP complete.
17. Phase 1.20-QC
   Dashboard API cleanup + performance guardrails complete (module split, startup migration, summary-only GET cli-engines, redaction/capping, stronger dashboard smoke).
18. Phase 1.21
   Browser Dashboard MVP complete: browser UI served at `/` with API under `/api/*`.
19. Phase 1.21-QC
   Browser dashboard frontend safety complete: safe DOM rendering, frontend redaction/escaping/render tests, API error hardening, and strengthened web smoke enabled mode.
20. Phase 1.22
   Cache Layer MVP (next active phase).
21. Phase 1.23
   Provider/CLI Setup Flow.
22. Phase 1.24
   Partner Benchmark UX.
23. Phase 1.25
   Mixed Mode / Matchmaker UX.
24. Phase 1.25-QC
   Matchmaker Strategy + Privacy Guardrails.
25. Phase 1.26
   Mixed Mode Plan Persistence + Mock Execution MVP.
26. Phase 1.26-QC
   Mixed Mode Execution Safety.
27. Phase 1.27
   Final QC / Production Prep.

## Non-goals

- Replacing the deterministic Arena MVP with an LLM judge in Phase 1.7
- Automatic benchmark harvesting from live providers
- LLM-as-judge rollout (still future)
- Final council aggregation logic
- UI dashboards
- Expanded MCP write tools