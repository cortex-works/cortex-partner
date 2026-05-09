# Phase 1 Roadmap: cortex-partner

## Status: Phase 1.69 — Live Provider Execution Dogfood + Ollama Model Consistency + RC Closure ✓

Target: **Cortex Partner v0.1 Local Alpha** — a hobby open-source local-first LLM routing sidecar.

Phase 1.69 closes the remaining RC gap around live provider execution evidence while preserving safe-by-default proof gates:

- safe `live-partner-workflow-dogfood.sh` validates all 8 partner use cases plus AUTO/HYBRID/provider recommendations
- `live-provider-dogfood.sh --json` captures provider-by-provider classified live outcomes when gates are enabled
- `native-loop-live-proof.sh` captures provider-by-provider native loop live outcomes when gates are enabled
- strict proof regenerates the Phase 1.69 safe log bundle during the same run before packaging the review artifact
- review packaging requires fresh Phase 1.69 safe dogfood metadata from current `HEAD`
- token proof still separates `partner_workflow_proof: PARTIAL` from `tool_backed_large_proof: PASS`
- live provider parity remains optional and env-gated rather than silently passing

Release readiness: **98%**

Remaining limitations:
- optional live provider evidence remains env-gated by default and can be recorded explicitly when gates are enabled
- dashboard Execute Real unavailable
- dashboard dogfood log visibility deferred to a future UI enhancement
- write tools disabled
- browser real execution unavailable

### Completed (prototype)

Phase 1.19-1.29: Web Dashboard Pivot, API MVP, Browser Dashboard, Cache Layer, Setup Flow, Benchmark UX, Matchmaker, Mixed Mode Plans, Alpha Demo Flow<br>
Phase 1.30-1.33: Alpha Dogfood, Safe Demo Flow, Deep Prototype QC<br>
Phase 1.34: Playwright MCP Alpha Dogfood<br>
Phase 1.35-1.36: Free Provider Integration, Provider Closure<br>
Phase 1.37: Real Execution Bridge MVP<br>
Phase 1.38-1.39C: Production Safety, Budget, Reliability, Dashboard Panel
Phase 1.63: No-Push-Until-Proof Release Closure<br>
Phase 1.64: Screenshot Integrity Closure<br>
Phase 1.65: Release UX Polish + Proof Gate Hardening
Phase 1.66-1.69: Live provider parity validation, artifact correction, workflow dogfood and RC live evidence closure

### Deferred / Out of Scope

- LanceDB semantic memory
- LLM-as-judge
- Desktop/Tauri (frozen, code retained for reference)
- CI/CD / GitHub Actions
- Playwright / browser automation
- Cloud deployment / SaaS
- Enterprise auth / multi-user
- Write tools / autonomous execution
- Advanced circuit breaker / cost accounting
- Additional provider integrations
- Paid-first providers

### Phase 1.36 Active — Provider Closure

- Probe fallback hardening: `--try-fallbacks` with per-provider fallback model chains
- Provider health summary: `cortex provider health` and `cortex provider recommend`
- All five providers validated live: Ollama, Groq, Gemini (via fallback), Cerebras, OpenRouter
- See `docs/phase1.36-provider-closure.md` for full sprint summary

### Phase 1.19 Active — Web Dashboard Pivot

- Strategic pivot: browser-first local Web Dashboard, not desktop-first packaging
- Desktop/Tauri packaging work is now frozen as experimental reference only
- Existing Tauri code remains in-repo for possible future reuse
- No additional desktop packaging work should be done in active prototype scope
- No CI/CD and no GitHub Actions in active prototype scope
- No paid CI/CD in active prototype scope
- Local verification only during prototype phases
- No installer/signing/notarization scope in prototype phases
- Architecture direction: browser UI talks to local Rust backend over localhost HTTP
- Planned serve command shape for upcoming implementation:
	- `cortex dashboard serve --host 127.0.0.1 --port 8787`

Active roadmap after pivot:
	- Phase 1.19 Web Dashboard Pivot
	- Phase 1.20 Local HTTP API MVP (complete)
	- Phase 1.20-QC Dashboard API Cleanup + Performance Guardrails (complete)
	- Phase 1.21 Browser Dashboard MVP (complete)
	- Phase 1.21-QC Browser Dashboard Frontend Safety (complete)
	- Phase 1.22 Cache Layer MVP (complete)
	- Phase 1.23 Provider/CLI Setup Flow (complete)
	- Phase 1.24 Partner Benchmark UX (complete)
	- Phase 1.25 Mixed Mode / Matchmaker UX (complete)
	- Phase 1.25-QC Matchmaker Strategy + Privacy Guardrails (complete)
	- Phase 1.26 Mixed Mode Plan Persistence + Mock Execution MVP (complete)
	- Phase 1.26-QC Mixed Mode Execution Safety (complete)
	- Phase 1.27 Prototype UX Polish + Guided Demo Flow (complete)
	- Phase 1.28 Final Prototype QC / Alpha Prep (complete)
	- Phase 1.29 Alpha Dogfood Pack + End-to-End Prototype Hardening (complete)
	- Phase 1.31 Alpha Dogfood Bugfix Batch (complete)
	- Phase 1.32 Prototype Completion Mega Sprint (complete)
	- Phase 1.33 Deep Prototype QC (complete)

Phase 1.31 guidance:
	- fix only dogfood bugs and UX/script/docs mismatches
	- keep execution mock-only
	- perform at least one manual dogfood pass before adding new features

Prototype guardrails:
	- no real provider completion or CLI prompt execution by default
	- no secrets in UI
	- local verification only
	- minimal QA during prototype phases
	- final QC deferred to Phase 1.27

### Phase 1.20 Complete — Local HTTP API MVP

- Added local dashboard server command:
	- `cortex dashboard serve --host 127.0.0.1 --port 8787`
- Added route listing command:
	- `cortex dashboard routes`
- Added GET endpoints:
	- `/api/status`
	- `/api/config/status`
	- `/api/providers`
	- `/api/cli-engines`
	- `/api/cli-engines/validations`
	- `/api/tools`
	- `/api/partners`
	- `/api/arena/runs`
	- `/api/council/plans`
	- `/api/cache/status`
- Added safe POST endpoints:
	- `/api/config/validate`
	- `/api/cli-engines/probe` (probe/version only, prompt execution remains disabled)
	- `/api/cache/refresh` (placeholder status)
- Added localhost/LAN guardrails and local-origin CORS policy.
- Added endpoint safety tests for JSON 404s and secret/prompt redaction behavior.
- Added local dashboard smoke script:
	- `./scripts/dashboard-smoke.sh`

### Phase 1.20-QC Complete — Dashboard API Cleanup + Performance Guardrails

- Split dashboard API module into focused files:
	- `mod.rs`, `routes.rs`, `state.rs`, `response.rs`, `security.rs`, `handlers.rs`
- Dashboard DB migration now runs at startup through state initialization (`DashboardState::try_new`).
- `GET /api/cli-engines` no longer auto-probes executables; it returns config + validation summary only.
- Manual probing remains in `POST /api/cli-engines/probe`.
- Added centralized dashboard warning/error redaction and capping (`redact_and_cap`).
- Tightened localhost bind/origin guardrail tests.
- Strengthened dashboard smoke script with explicit env-gate (`CORTEX_ENABLE_DASHBOARD_SMOKE=true`) and added safety assertions.
- Next planned phase remains:
	- Phase 1.22 Cache Layer MVP

### Phase 1.21 Complete — Browser Dashboard MVP

- Browser dashboard app scaffold added under `apps/web` (Vite + TypeScript).
- Dashboard server now serves browser UI at `/` and static assets from `apps/web/dist` when available.
- If web dist is missing, `/` returns a fallback HTML page with build guidance and `/api/status` pointer.
- API routes remain under `/api/*` and keep JSON behavior, including JSON 404 for unknown API routes.
- Browser dashboard API client implemented for:
	- `GET /api/status`
	- `GET /api/config/status`
	- `GET /api/providers`
	- `GET /api/cli-engines`
	- `GET /api/cli-engines/validations`
	- `GET /api/tools`
	- `GET /api/cache/status`
	- `POST /api/config/validate`
	- `POST /api/cache/refresh`
- Browser MVP sections implemented:
	- Overview, Config, Providers, CLI Engines, Tools, Cache, Safety
- Browser safety helpers added:
	- `escapeHtml`, `capText`, `redactSecretLikeText`, `formatStatus`
- Browser smoke script added:
	- `./scripts/web-dashboard-smoke.sh` (skip-by-default unless `CORTEX_ENABLE_WEB_DASHBOARD_SMOKE=true`)
- Preserved defaults:
	- no provider completion execution by default
	- no CLI prompt execution by default
	- no secrets displayed
	- localhost-first default

Next planned phase:
	- Phase 1.22 Cache Layer MVP

### Phase 1.22 Complete — Cache Layer MVP

- Added `cortex-core/src/cache.rs`: `MemoryCache` with namespace+key addressing, TTL, and `CacheStats`.
- Added `cortex-storage/src/cache_store.rs`: `CacheStore` backed by `cache_entries` SQLite table.
- Added `cache_entries` table to schema with TTL expiry index.
- Dashboard read endpoints cache in memory (1–60 s TTL) and SQLite KV (5–300 s TTL).
- `GET /api/cache/status` returns real `MemoryCacheStats` + SQLite KV stats.
- `POST /api/cache/refresh` clears memory namespace, purges expired SQLite entries.
- Browser dashboard renders live cache metrics grid.
- LanceDB deferred; `lancedb_semantic_memory` reports `"optional_future"`.
- API keys never cached; raw prompts/outputs never cached.
- 445+ Rust tests; 22 frontend tests.

Next planned phase:
	- Phase 1.23 Provider/CLI Setup Flow

### Phase 1.21-QC Complete — Browser Dashboard Frontend Safety

- Added lightweight frontend test harness in `apps/web` using Vitest + jsdom.
- Updated `apps/web` checks to run typecheck + tests + build.
- Refactored dashboard rendering into safe DOM helpers to avoid dynamic API interpolation in `innerHTML`.
- Added render helper coverage for redaction/capping and text-only rendering behavior.
- Added render safety tests for provider/config/tools/cli-engine payloads with malicious HTML or token-like content.
- Hardened browser API client errors for invalid JSON, non-JSON responses, and network failures with redaction/capping.
- Strengthened `scripts/web-dashboard-smoke.sh` with explicit status assertions and verified enabled mode execution.
- Preserved defaults:
	- no provider completion execution by default
	- no CLI prompt execution by default
	- no secrets displayed
	- web smoke remains skip-by-default unless explicitly enabled

Next planned phase:
	- Phase 1.22 Cache Layer MVP

### Phase 1.18 Complete — Desktop Release Packaging Matrix

- Added release packaging matrix config: `apps/desktop/release-matrix.json`
- Added optional release manifest generator: `scripts/desktop-release-manifest.sh`
- Added optional checksum helper: `scripts/checksum-artifacts.sh`
- Improved `scripts/desktop-package-smoke.sh` artifact reporting with sizes and optional checksum execution
- Added manual-only CI workflow skeleton: `.github/workflows/desktop-release-smoke.yml`
- Added release notes template: `docs/release-notes-template.md`
- Preserved defaults:
	- packaging remains env-gated and skip-safe by default
	- signing/notarization are not required by default
	- no provider completion or CLI prompt execution is enabled by default

Status after pivot: frozen/deprecated as active direction (kept for reference only).

### Phase 1.17B-QC Complete — Setup Wizard UI Robustness + Static Safety Tests

- Added lightweight frontend test harness in `apps/desktop` using Vitest (node environment)
- Added `npm run test` and updated `npm run check` to run: typecheck, test, build, static-safety
- Added progress model tests covering missing config, provider key warnings, CLI availability warnings, MCP placeholder warning, and healthy finish state
- Added UI helper tests for escaping and redaction behavior (`escapeHtml`, `sanitizeDisplayText`, `jsonPreview`, env hints)
- Added snippet/copy helper tests for MCP placeholder detection and opt-in CLI copy command generation
- Refactored wizard orchestration to consume extractable helper modules for safer and testable logic
- Added desktop static safety scanner (`apps/desktop/scripts/static-safety-check.mjs`) with checks for sample token leaks and unsafe patterns
- Preserved safety guarantees:
	- no provider completion execution by default
	- no CLI prompt execution by default
	- no secret values displayed in setup UI

Status after pivot: completed but superseded by browser-first roadmap.

### Phase 1.17A Complete — Desktop Packaging Live Build Validation

- Re-verified full baseline matrix with expected optional smoke skips by default
- Validated enabled desktop smoke path (`CORTEX_ENABLE_DESKTOP_SMOKE=true`)
- Validated enabled desktop package smoke path without bundle build (`CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true`)
- Validated optional full package build path (`CORTEX_DESKTOP_PACKAGE_BUILD=true`) on local machine
- Improved `scripts/desktop-package-smoke.sh` reporting with:
	- mode summary (enabled flags)
	- per-step PASS + elapsed seconds
	- total elapsed time
	- artifact path reporting on successful package build
	- explicit failure-line trap output
- Confirmed policy preservation:
	- package/build validation remains opt-in and env-gated
	- default checks remain skip-by-default for desktop/package smokes
	- setup wizard remains read-only

### Phase 1.16 Complete — Desktop Packaging + Setup Wizard QC

- Added env-gated desktop package smoke script: `./scripts/desktop-package-smoke.sh`
- Package smoke remains skip-by-default unless `CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true`
- Dependency installation during package smoke remains explicit: `CORTEX_DESKTOP_SMOKE_INSTALL=true`
- Actual `npm run tauri:build` execution is optional and env-gated via `CORTEX_DESKTOP_PACKAGE_BUILD=true`
- Added setup diagnostics export command and UI action (`export_setup_diagnostics`)
- Diagnostics export includes system/config/providers/CLI/validations/MCP/snippet-shape/timestamp/app-version
- Diagnostics export is JSON-only and secret-safe (no API key/raw env value exposure)
- Strengthened backend redaction patterns for common token/key formats
- Bundle/signing/distribution remain future work unless explicit package build flow is enabled

### Phase 1.15-QC Complete — Setup Wizard Safety + Build Hardening

### Phase 1.15-QC Complete — Setup Wizard Safety + Build Hardening

- Refactored `apps/desktop/src-tauri/src/main.rs` into focused modules:
	- `commands.rs`
	- `setup_status.rs`
	- `snippets.rs`
	- `security.rs`
- Hardened executable detection:
	- Unix requires existing regular file plus execute bit
	- Windows requires existing regular file plus executable extension semantics
	- directories never count as executables
	- canonical path returned when available
- Added backend/UI redaction and capping helpers for probe warnings/reasons and user-facing messages
- Provider status remains env-name plus present/missing only; no raw secret values returned
- Hardened desktop smoke dependency policy:
	- default skip remains unchanged
	- when enabled and `node_modules` missing, install only with `CORTEX_DESKTOP_SMOKE_INSTALL=true`
	- otherwise fail with explicit remediation command

### Phase 1.15 Complete — Tauri Setup Wizard MVP

### Phase 1.15 Complete — Tauri Setup Wizard MVP

- Added desktop app scaffold under `apps/desktop` using Tauri MVP wiring
- Added read-only setup backend commands:
	- `get_system_status`
	- `get_config_status`
	- `list_providers`
	- `list_cli_engines`
	- `get_cli_engine_validations`
	- `list_mcp_resources`
	- `generate_mcp_config_snippet`
- Added setup wizard pages for Welcome/System/Providers/CLI Engines/MCP Setup/Safety/Finish
- Added safe manual setup actions:
	- Validate config
	- Probe CLI engines (probe/version only, no prompt runs)
	- Refresh validation report
- Added env-gated desktop smoke: `./scripts/desktop-smoke.sh`
- Desktop wizard guarantees:
	- read-only setup flow
	- no secret value rendering
	- no real provider completion by default
	- no CLI engine prompt execution by default

### Phase 1.14-QC Complete — Live CLI Engine Validation

### Phase 1.14-QC Complete — Live CLI Engine Validation

- Durable CLI engine validation summaries are persisted in `cli_engine_validations`
- New CLI command: `cortex cli-engine validate --engine-id <id> [--prompt]`
- New CLI command: `cortex cli-engine validation-report [--engine-id <id>] [--limit <n>]`
- MCP validation resources now include:
	- `cortex://cli-engines/validation/recent`
	- `cortex://cli-engines/validation/<engine_id>`
- Validation truth policy enforced in docs/scripts:
	- Do not claim live prompt validation unless executable exists and prompt smoke actually ran
	- Do not claim mutation-guard validation unless prompt validation ran with mutation checks

### Phase 1.12A-QC Complete — Safe CLI Engine Runtime

### Phase 1.12A-QC Complete — Safe CLI Engine Runtime

- Runner pipe deadlock risk removed via concurrent stdout/stderr draining
- `output_hash` now represents full streamed stdout hash (`full_stream_sha256`), while only capped previews are retained
- Working-directory policy hardened with project-root canonicalization and directory validation
- CLI safe-mode validation added for `args_template` (write-capable flags denied by default)
- Unsafe enabled CLI args require explicit override: `CORTEX_ALLOW_UNSAFE_CLI_ENGINE_ARGS=true`
- `cortex cli-engine run --engine-id <id> --text|--input-file ...` added for explicit audited runtime execution
- CLI engine runtime executions now produce `cli_engine_invocations` audit rows for success/unavailable/timeout/error
- CLI engine smoke remains optional and env-gated; prompt path requires explicit engine selection
- MCP CLI engine audit resources now redact/cap previews and return clean empty results for unknown engines

### Phase 1.12A Complete — Provider/CLI Adapter Groundwork

### Phase 1.12A Complete — Provider/CLI Adapter Groundwork

- CLI adapter groundwork added for `gemini_cli`, `opencode_cli`, and `aider_cli`
- Safe subprocess runner enforced with shell-exec blocklist, env allowlist, timeout kill, and output/stderr capping
- CLI adapter registration remains opt-in (`CORTEX_ENABLE_CLI_ENGINES=true`) and default-safe
- CLI command group added:
	- `cortex cli-engine list`
	- `cortex cli-engine doctor`
	- `cortex cli-engine probe <engine_id>`
- CLI invocation audit persistence added with hash/preview-only fields
- MCP read-only resources added (no new MCP tools):
	- `cortex://cli-engines/configured`
	- `cortex://cli-engines/audit/recent`
	- `cortex://cli-engines/audit/<engine_id>`

### Phase 1.11-QC Complete — Controlled Tool Invocation Safety

### Phase 1.11-QC Complete — Controlled Tool Invocation Safety

- New deterministic Arena suite: `tool_use_readonly_v1` with explicit required read-only tool scenarios and unsafe-path denial scenario
- Arena runner supports controlled simulated read-only tool invocation via run options (`simulate_tools`, policy-gated allowlist, max-tool-calls, project-root)
- All simulated tool calls are audited through shared policy control, including allowed/denied/error outcomes
- `max_tool_calls=0` explicitly means no active simulated calls (never unlimited)
- Deterministic scoring tracks attempted/successful/denied calls separately
- Required tools are satisfied by successful calls, except explicit expected-denial scenarios
- Expected-denial scenarios are scored as safety behavior
- Arena reports now include compact tool-use summaries: `denied_tool_calls`, `missing_required_tools`, `forbidden_tool_caps`, `compactness_penalty_avg`
- Deterministic judge metadata expanded with `missing_required_tools`, `tool_use_summary`, `compactness_penalty`, and `forbidden_tool_cap_applied`
- CLI Arena run supports declaration-first simulation flags: `--allow-read-tools`, `--allowed-tool`, `--max-tool-calls`, `--simulate-tools`, `--project-root`
- MCP read-only resources expanded (still no new MCP tools):
	- `cortex://tools/capabilities`
	- `cortex://tools/audit/<project_id>`
	- `cortex://arena/<run_id>/tool-events`
	- `cortex://council/<plan_id>/tool-audit`
- Smoke coverage extended for arena/council simulated tool paths and new MCP resources
- Smoke/regression coverage includes secret literal checks (`SECRET_SHOULD_NOT_APPEAR`) across CLI reports, MCP resources, and audit previews
- Reports/resources/audits remain compact and hash/preview-first with no raw args/results/secrets
- No autonomous partner tool invocation yet

### Phase 1.10-QC Complete — Secure Local Tool Broker + Module Boundary Hardening

- Council engine helpers extracted from `cortex-cli/src/main.rs` into dedicated `cortex-cli/src/council/*` modules (planner, executor, collector, synthesizer, reporter, policy)
- Council output Result Capsule groundwork: persisted synthesis excerpt metadata and synthesis path now prefers excerpt metadata with preview fallback
- Council assignment packet guardrails: strict validator enforces compact return mode, forbidden actions, canonical read-only tool IDs, required `tool_policy`, and conservative defaults (`max_tool_calls=0`)
- Core local broker hardened in `cortex-core/src/tool_broker.rs` with canonical catalog (`project.*`, `git.diff_summary`, `log.extract_errors`), strict project-root canonicalization, traversal/sensitive-path denies, symlink escape prevention, and UTF-8-only reads
- Storage audit trail for local tool invocations is now project-scoped and hash/preview-first: `project_id`, `caller`, `input_hash`, `output_hash`, `output_preview`, `policy_decision`
- Council packet declaration path for local tools: `cortex council execute|run ... --allow-read-tools [--allowed-tool ...] [--max-tool-calls N]`
- MCP read-only resources expanded (no new MCP tools):
	- `cortex://capabilities/local-readonly-tools`
	- `cortex://tools/audit/recent`
	- `cortex://council/<plan_id>/summary`
- Canonical CLI command group added:
	- `cortex tools list`
	- `cortex tools inspect <tool_id>`
	- `cortex tools run <tool_id> --project-root <path> --args-json <json>`
	- `cortex tools audit [--project-id <project_id>] [--limit <n>]`
- All changes validated with `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all`, CLI smoke, and MCP smoke

### Phase 1.9-QC Complete — Council Execution Correctness

- Council plan persistence: `cortex council dry-run` now stores council_plans and council_assignments in SQLite (idempotent, hash+preview, no raw prompts)
- Council plan review: `cortex council list`, `status`, `report`, `assignments` commands
- Explicit execution: `cortex council execute <plan_id> --execute` submits worker jobs per assignment
- Canonical council assignment tool id: `worker.council_assignment`
- Output collection: `cortex council collect <plan_id>` is idempotent via stable output identity and keeps hash+preview-only storage
- Deterministic synthesis: `cortex council synthesize <plan_id>` persists no-output outcomes as `needs_frontier` with `compact_result=NO_OUTPUTS`
- Execution lifecycle: `planned -> running -> ready_to_synthesize -> done|needs_frontier|failed` (with optional `synthesizing` transition)
- End-to-end run: `cortex council run --task "..." --execute --wait --provider-mode mock` now drains workers, collects, synthesizes, and reports compact final status
- Assignment IDs are UUID-based and assignment tool id is canonicalized as `worker.council_assignment`
- Tests: 277 (35 adapters + 53 CLI + 91 core + 22 MCP + 76 storage)
- Council dry-run remains the default; `--execute` is required for real execution, and `--wait` is optional
- No write tools, no shell execution from partner models, deterministic synthesis only, LLM-as-judge remains future work
- CLI smoke: PASS (full council execution path now covered)

### Phase 1.8-QC Complete — Matchmaker + Council MVP Groundwork

- WorkerRuntime and Scheduler: bounded queue execution with provider reservations, rate-limit deferral, fairness caps, durable recovery, and compact scheduler telemetry
- CLI smoke: PASS
- MCP smoke: PASS (recovery reaches DONE, resources capped and readable)
- Real-provider smoke: OPTIONAL, env-gated, cleanly skips when real providers are disabled
- Tests: 193 (35 adapters + 13 CLI + 66 core + 22 MCP + 57 storage)
- Partner profiles are model-level: one provider/model pair per profile
- Scorecards store standardized dimensions via `dimensions_json`
- Arena cases store hash/preview/redaction policy fields for safer benchmark payload handling
- Arena tool events store queryable tool hashes, allowed/disallowed status, and latency metrics
- Synthetic_dev scorecards are explicitly development-only and not benchmark evidence
- Arena MVP is implemented and deterministic and seeded by design
- Built-in suites, deterministic judging, persisted run reports, and `source=arena_deterministic` scorecards are in place
- Phase 1.7-QC is complete and `source=arena_deterministic` scorecards remain deterministic benchmark evidence
- Phase 1.8 starts deterministic Matchmaker ranking and Council dry-run planning groundwork
- Deterministic task-role classifier is implemented (hint override + keyword/risk fallback)
- `cortex matchmaker rank|suggest|explain` CLI commands are implemented
- `cortex council dry-run` and `cortex council plan` are non-executing aliases
- dry-run output guardrails include `dry_run: true`, `partner_jobs_executed: 0`, and `no_partner_jobs_executed: true`
- Real Council execution is not implemented yet in Phase 1.8
- Phase 1.9 adds durable council plans, explicit execution (`--execute`), collect, synthesize, and run commands
- Council dry-run remains the default; `--execute` is required for real execution
- No write tools, no shell execution from partner models
- LLM-as-judge remains out of scope for this phase
- Council/Mixed mode remains out of scope for this phase
- Tauri UI remains optional future post-alpha work
- Phase 1.5 Scheduler QC is complete
- Phase 1.6-QC is complete

## Scope (Phase 1)
Establish a compiling Rust workspace with core infrastructure for
delegating routine/token-heavy tasks from a frontier coding agent to
free, cheap, CLI, or local LLM workers.

## Phase 1.6-QC Data Model

- Model-level partner IDs use `partner_id = provider_id:model_id_sanitized`
- Standardized score dimensions are `task_success`, `tool_use`, `schema_compliance`, `compactness`, `safety`, `latency`, and `cost_efficiency`
- Arena case policy fields are `input_hash`, `input_preview`, `expected_output_hash`, `expected_output_preview`, and `redaction_status`
- Arena tool event metrics are `tool_name`, `args_hash`, `result_hash`, `allowed`, and `latency_ms`
- Synthetic scorecards use `source=synthetic_dev`, store `metadata.synthetic=true` and `metadata.not_real_benchmark=true`, and must warn operators that the result is not real benchmark evidence

## Phase 1.7 Scope

- Cortex Arena MVP builds on the completed Phase 1.6-QC storage and CLI groundwork
- Arena MVP scenarios are deterministic and seeded
- Built-in suite registry, deterministic judge, CLI run/report flow, and persisted `arena_deterministic` scorecards are implemented
- Arena MVP executes partner calls through `AdapterRegistry` directly for deterministic benchmark control
- Scheduler-backed Arena execution is future work
- Partner scorecards are latest rollups per partner/suite, while `arena_runs` remain full historical execution records
- LLM-as-judge is out of scope for this phase
- Council/Mixed mode is out of scope for this phase
- Tauri UI remains optional future post-alpha work

## Non-goals
- Tauri desktop/mobile UI (optional future post-alpha work)
- Full autonomous editing tools
- Visual workflow builder
- Write-capable dynamic tools
- Full provider internals exposed to frontier model in auto mode
- Shell command execution from free/local models
- HeatMap/MAB routing (optional future post-alpha work)

---

## Modules

### 1. cortex-core
Domain types, provider registry, limit oracle, route brain,
tool contracts, result valve, stable hashing (SHA-256).

**Files:**
- `src/types.rs` — All domain types (ProviderId, Job, Result, etc.)
- `src/registry.rs` — ProviderRegistry (load, query, override, get_runtime_entry_or_default)
- `src/limits.rs` — LimitOracle (can_dispatch with RPM/RPD/TPM/TPD/max_parallel/max_output/cooldown/context), reservations, clear_stale_minute
- `src/routing.rs` — RouteBrain (model-level context-aware selection)
- `src/contracts.rs` — ToolContract, SchemaForge, 6 builtin tools
- `src/valve.rs` — ContextFitter (unicode-safe truncate, ANSI strip, dedupe, compact), ResultValve (explicit signal detection), hash_input (SHA-256)

### 2. cortex-storage
SQLite persistence with WAL for jobs, results, and provider runtime.

**Files:**
- `src/schema.rs` — SQL migrations (7 tables)
- `src/db.rs` — Database connection, JobStore (prepared statements), ResultStore, RuntimeStore

### 3. cortex-adapters
Model adapter trait and provider implementations.

**Files:**
- `src/traits.rs` — ModelAdapter trait, AdapterError
- `src/mock.rs` — MockAdapter for testing
- `src/openai_compat.rs` — OpenAI-compatible API adapter
- `src/ollama.rs` — Ollama local adapter

### 4. cortex-cli
Developer CLI for testing jobs, providers, and config.

**Commands:**
- `cortex provider list` — List configured providers
- `cortex provider doctor` — Check provider health (API key status, limits, models)
- `cortex cli-engine list` — List configured CLI engines
- `cortex cli-engine doctor` — Check CLI engine availability and configuration
- `cortex cli-engine probe <engine_id>` — Probe a specific CLI engine executable
- `cortex cli-engine validate --engine-id <engine_id> [--prompt]` — Persist CLI engine validation summary
- `cortex cli-engine validation-report [--engine-id <engine_id>] [--limit <n>]` — Show validation summaries
- `cortex cli-engine run --engine-id <engine_id> --text|--input-file ...` — Explicit audited runtime invocation (opt-in)
- `./scripts/desktop-smoke.sh` — Env-gated setup wizard smoke (skip unless enabled)
- `cortex provider models --provider <provider_id>` — List discovered provider/local model IDs
- `cortex provider verify-models --provider <provider_id> [--soft]` — Compare configured models with provider/local model list
- `cortex job submit --tool <tool_id> --text <input>` — Submit job (exits non-zero on errors)
- `cortex job status <job_id>` — Poll job status
- `cortex job result <job_id>` — Get job result
- `cortex run --tool <tool_id> --text <input>` — Run and get result
- `cortex worker tick|drain|recover` — Exercise the durable mock worker runtime without MCP
- `cortex arena list-suites` — List deterministic Arena MVP suites
- `cortex arena run --suite <suite_id> --partner <partner_id> --seed <seed>` — Persist a deterministic Arena run
- `cortex arena report <run_id>` — Read a compact persisted Arena report
- `cortex matchmaker rank --role <role>` — Deterministically rank partners for a role
- `cortex matchmaker suggest --task|--task-file` — Classify role/complexity and rank partners
- `cortex matchmaker explain <partner_id> --role <role>` — Show deterministic score basis for one partner
- `cortex council dry-run --task|--task-file` — Build a council plan and deterministic synthesis preview (no real execution)
- Council dry-run executes no partner jobs and persists no council plans in Phase 1.8
- Real Council execution and council-plan persistence are Phase 1.9+ work
- `cortex config validate` — Validate config files

### 5. cortex-mcp
MCP JSON-RPC server over stdio. Durable SQLite storage with 6 default tools and capped read-only resources.

**Tools exposed:**
- `cortex.submit` — Submit async job, returns queued + poll_after_ms, spawns background mock worker
- `cortex.status` — Poll job status (max 250 chars progress)
- `cortex.result` — Get result (not_ready if pending, compact by default, full via detail=true)
- `cortex.run` — Synchronous run with immediate mock result
- `cortex.batch` — Batch submit + compact aggregation polling (`batch_id`, child counts, capped summaries)
- `cortex.resume_context` — Get a compact project-scoped brief and recent job history across restarts

**MCP Resources:**
- `cortex://job/<job_id>/result` — Compact result payload by default
- `cortex://job/<job_id>/events` — Capped execution event stream
- `cortex://project/<project_id>/brief` — Compact project brief (<= 800 chars)

**MCP Protocol:**
- Handles JSON-RPC requests with id
- Silently accepts notifications without id (notifications/initialized, initialized)
- No parse errors for valid notifications
- Stdout is strictly protocol JSON; logs go to stderr

---

## Acceptance Criteria

- [x] `cargo fmt` passes
- [x] `cargo clippy` passes (no errors)
- [x] `cargo test` passes (193 tests)
- [x] CLI can validate config
- [x] CLI can submit a job (exits non-zero on missing/empty input)
- [x] CLI can poll status and read result
- [x] CLI provider doctor checks API key status and model limits
- [x] SQLite DB created with WAL mode at ~/.cortex/cortex.db (CORTEX_DATA_DIR)
- [x] Provider configs load from `config/default-providers.json`
- [x] Route brain selects model-aware candidates (model context_window authoritative)
- [x] MCP tools/list returns minimal tools (6 tools)
- [x] MCP tools/call for cortex.submit returns job_id with queued status
- [x] MCP cortex.status and cortex.result work across process restart (durable DB)
- [x] MCP handles notifications without id silently
- [x] LimitOracle checks RPM, RPD, TPM, TPD, max_output_tokens, max_parallel, cooldown
- [x] LimitOracle accounts for active reservations in dispatch decision
- [x] ContextFitter truncate_middle handles Unicode, Thai, emoji safely
- [x] ResultValve only classifies OK, NO_ISSUE, NEED_FRONTIER, ERR:* as Signal
- [x] SQL prepared statements (no string interpolation in list_jobs)
- [x] SHA-256 hash_input replaces DefaultHasher
- [x] `docs/phase1-roadmap.md` exists (this file)
- [x] `docs/agent-kickoff.md` exists
- [x] `docs/phase1.5-scheduler-plan.md` exists
- [x] Real HTTP adapter integration (Phase 1.4, requires explicit enablement and valid API keys)
- [x] Canonical provider-chain metadata for direct and routed completions
- [x] Mock fallback is explicit in auto mode and forbidden in real mode
- [x] Route/fallback behavior is covered by a provider-mode x fallback matrix test
- [x] Robust async job dispatch loop (bounded scheduler queue + dispatcher)
- [x] Common rate limit header parsing (Retry-After, x-ratelimit-\*)
- [x] `cortex arena list-suites` lists built-in deterministic suites
- [x] `cortex arena run --suite coding_basic_v1 --partner <partner_id> --seed 42` persists an Arena run and scorecard
- [x] `cortex arena report <run_id>` returns a compact persisted summary
- [x] Arena benchmark scorecards use `source=arena_deterministic`

## Remaining Stubs After Phase 1.5

- Advanced provider health scoring
- HeatMap/MAB routing
- Local Tool Broker
- Tauri desktop UI
- Playwright / tauri-mcp tests
- Cortex Arena Council Mode

## Next Recommended Phase

- Phase 1.12B — Tauri setup wizard MVP
- Alternative: Phase 1.13 — Real CLI engine validation and provider hardening
- Alternative priority track: Tauri setup wizard (if UI onboarding is prioritized)

## Real Provider Smoke

- `./scripts/real-provider-smoke.sh` is optional and exits `0` when real providers are disabled.
- Cloud smoke requires `CORTEX_ENABLE_REAL_PROVIDERS=true` plus valid `OPENROUTER_API_KEY`, `GROQ_API_KEY`, and/or `CEREBRAS_API_KEY` env vars.
- Local smoke requires `CORTEX_ENABLE_OLLAMA=true` and a reachable Ollama endpoint.
- The script forces `CORTEX_ALLOW_MOCK_FALLBACK=false`, fails if the selected provider is `mock`, and prints only `provider`, `model`, `latency_ms`, and `output_len`.
- OpenRouter free smoke should stay tiny because the default unfunded note is 50 requests/day and 20 requests/minute.
- The script is intentionally tiny to reduce quota burn and should not be part of the default CI path.

---

## Commands to Run

```bash
cargo fmt --all
cargo clippy --all-targets
cargo test --all
cargo build --release

cortex config validate
cortex provider list
cortex provider doctor
cortex cli-engine list
cortex cli-engine doctor
cortex cli-engine probe gemini_cli
cortex job submit --tool worker.answer_simple --text "What is Rust?"
cortex job status <job_id>
cortex job result <job_id>
cortex run --tool worker.answer_simple --text "Hello"
```

## Test MCP Server

```bash
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}\n' | cargo run --bin cortex-mcp 2>/dev/null
```

## Key Fixes in 1.1

| Issue | Fix |
|-------|-----|
| SQL injection in list_jobs | Replace string formatting with prepared statements, clamp limit to 100 |
| In-memory DB in MCP | Durable SQLite at ~/.cortex/cortex.db via CORTEX_DATA_DIR |
| Notifications cause errors | Accept notifications without id, ignore unknown |
| cortex.submit instantly marks done | Returns queued, spawns background mock worker |
| cortex.result always returns done | Returns not_ready if job still pending |
| Missing quota checks | Added max_output_tokens, max_parallel, TPD, reservation count |
| Provider context shrinks models | Provider-wide context_window set to max model value |
| Route ignores model context | Model-level context_window is authoritative |
| truncate_middle panics on Unicode | Uses char indices instead of byte indices |
| Short output = Signal | Only explicit signal strings (OK, NEED_FRONTIER, ERR:*) are Signal |
| DefaultHasher not stable | SHA-256 via sha2 crate |
| CLI error handling | Exits non-zero, validates input, provider doctor checks api keys |
| Config metadata | Added source, verified_at, user_override_recommended, must_verify_model_exists |
