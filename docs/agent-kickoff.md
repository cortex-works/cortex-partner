# Agent Kickoff Guide

## Current Phase: Normal Development — Compact Partner Workflow Mode

Target: Cortex Partner v0.1 Local Alpha — a hobby open-source local-first LLM routing sidecar.

For current normal-mode RC posture, use `docs/release-candidate-readiness.md` first, then `docs/publish-decision-packet.md` for publish/no-publish gating, then `docs/beta-readiness-roadmap.md` for post-release beta planning, then `docs/final-verification-matrix.md` for full proof coverage.

Normal development should produce a small changed-files review bundle, while full source/review artifacts remain release-mode work only. The current product focus is compact, read-only tool context for partner workflows and MCP dynamic tools. See [Release Candidate Readiness](release-candidate-readiness.md), `docs/release-candidate-report.md`, and `docs/release-readiness-report.md` when an explicit release task asks for the heavier path.

## Operating Modes

### Normal Development Mode

- Default deliverable is `cortex-partner-code-review-<sha>.zip` from `./scripts/package-code-review-bundle.sh`.
- Changed text files above `120000` bytes are patch-only by default in that zip and stay reviewable through redacted patch hunks under `git_truth/large_file_patches/`.
- Allowlisted changed text files may still be copied in full when they stay at or below the `250KB` hard cap.
- The bundle command now prints head/base refs, changed-path counts, largest copied vs patch-only files, and writes the same bundle summary into `REVIEW_MANIFEST.md`.
- Patch-only files remain review-covered through `git_truth/large_file_patches/` and are called out in the bundle summary.
- Default validation is `./scripts/normal-verify.sh`, not a giant chained shell command.
- Use `./scripts/normal-verify.sh --fast --serial-rust` for the preferred lighter targeted pass and `./scripts/normal-verify.sh --clippy --full-rust --serial-rust` when you intentionally want the heavier path with the Rust flake guard enabled.
- Use `./scripts/dashboard-planner-browser-proof.sh` only when you want the optional targeted browser proof for the planner panel; it uses mocked planner endpoints, validates `Copy Compact Summary`, stays headless by default unless you pass `--headed` or `--debug`, uses a cross-platform artifact guard, creates no screenshots/videos/traces/release artifacts on pass, and does not need live provider keys.
- Use `./scripts/dashboard-planner-browser-proof.sh --self-test` when you change the browser-proof guard helpers and want to run the cheap non-Playwright self-test.
- Use `CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh` when MCP compact resource refs, `resource_link` emission, or `resources/read` behavior changes.
- Each normal-verify step has a visible label, timeout, and dedicated log file; proof steps reuse `CORTEX_BIN=target/debug/cortex` when the binary is available.
- Do not generate full source archives, screenshot bundles, review artifacts, or release proofs unless explicitly requested.
- Do not run live provider dogfood unless explicitly requested.
- In normal mode, blockers should remain warnings unless they risk secret exposure, data loss, broken builds, or failing targeted validation.
- Large partner workflows should use compact dynamic tool result envelopes; small tasks may skip tools in hybrid mode.
- Coding-sidecar work should start with `cortex partner plan`, use `cortex partner budget` for compact context packs, and use `cortex partner route` for budget-aware provider selection.

### Release Mode

- Release mode is explicit: `CORTEX_RELEASE_MODE=true`.
- Before any release-mode action, require `CORTEX_RELEASE_MODE_APPROVED=true`, `CORTEX_STRICT_PROOF_APPROVED=true`, `CORTEX_RELEASE_ARTIFACTS_APPROVED=true`, `CORTEX_TAG_APPROVED=true`, and `CORTEX_PUBLISH_APPROVED=true`, then run `./scripts/release-mode-approval-check.sh` as a validation-only sanity check.
- Release mode may run strict proof, screenshot capture, phase log generation, full review artifacts, source archives, tag checks, and optional env-gated live provider evidence.
- Release-mode scripts should tell the operator to use `scripts/package-code-review-bundle.sh` for normal review work.

Key constraints for remaining work:
- Keep scope small and focused on local-first OSS release
- Do not add enterprise features
- Do not expand desktop/Tauri
- Do not add CI/CD
- Do not add new providers
- Do not add LanceDB or LLM-as-judge
- Do not add write tools or arbitrary shell execution
- Browser dashboard is local only
- CLI real execution is gated behind env vars
- API keys from env vars only

Compact partner workflow facts:
- `cortex tools dynamic-run <tool_id> --json-args '{}' --compact --json` returns a compact envelope.
- `cortex partner plan --workflow diff_triage --json` returns deterministic workflow id, task classification, mode, selected/skipped tools, provider/model recommendation, budget, safety notes, reason, and next actions.
- `cortex partner budget --workflow repo_summary --json` returns `ContextBudget`, `ContextBudgetDecision`, and `ContextPack` data with selected/omitted item ids and no raw full output.
- `cortex partner route --workflow repo_summary --json` returns selected provider/model/mode, `tools_first`, reason, fallback chain, rejected candidates, and the budget decision.
- The browser dashboard now renders the same data in a read-only `Partner Planner Readiness` panel with a 10-workflow selector, workflow preset descriptions, omitted-item visibility, fallback-chain visibility, progressive card updates as each endpoint settles, `Copy Compact Summary` for a local compact summary copy action, and a `Planner Proof Status` card with normal-mode proof commands and review labels. It does not run live providers or real tasks.
- `./scripts/partner-command-surface-proof.sh` validates `partner plan`, `partner budget`, `partner route`, and `partner workflow` JSON surfaces in normal mode with no live provider requirement.
- Standalone proof speed pattern: `cargo build --bin cortex`, then `CORTEX_BIN=target/debug/cortex ./scripts/partner-command-surface-proof.sh`, `CORTEX_BIN=target/debug/cortex ./scripts/partner-context-budget-proof.sh`, `CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh`, `CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh`, and `CORTEX_BIN=target/debug/cortex ./scripts/token-optimization-proof.sh`.
- Normal-mode dashboard readiness path: `./scripts/normal-verify.sh --fast --serial-rust` plus the standalone spot check `CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh`; add `./scripts/dashboard-planner-browser-proof.sh` only for the optional mocked browser click-through proof.
- If screenshots or traces are intentionally needed, do not repurpose the normal browser proof; use release mode or a manual debug run instead.
- `./scripts/run-with-timeout.py --self-test` validates the cross-platform timeout helper used by `./scripts/normal-verify.sh`.
- `./scripts/normal-verify-self-test.sh` validates the harness fast path, per-step logs, timeout exit `124`, and summary output.
- `cortex partner workflow --use-case repo_summary --mock-tools --compact --json` includes `compact_tools_used`, `compact_tool_results`, `estimated_context_tokens`, `raw_tool_tokens_avoided`, `final_summary`, and `safety_status`.
- `cortex partner workflow --all --mock-tools --json` covers 10 workflows: `repo_summary`, `diff_triage`, `bug_investigation_readonly`, `failing_test_triage`, `code_search_and_explain`, `provider_health_report`, `release_readiness_check`, `docs_consistency_check`, `dependency_surface_review`, `mcp_tool_audit`.
- Compact envelopes are summary-first and include capped previews, counts, omitted counts, byte counts, token estimates, resource refs, compact machine data, and safety flags.
- Safety flags should remain `read_only=true`, `secret_scanned=true`, `raw_output_stored=false`.
- MCP dynamic `tools/call` returns concise summary text, an optional `resource_link` content item only when a source URI has safe `resources/read` backing, compact JSON text, `structuredContent`, `compact_result`, and compatibility `resource_links`. Dynamic tools in `tools/list` advertise compact `outputSchema` metadata, and `./scripts/mcp-resource-read-proof.sh` validates bounded readback plus `.env` and traversal denial.
- `./scripts/partner-context-budget-proof.sh` now runs the command-surface baseline, proves the `diff_triage --max-input-tokens 2000` override, checks routes for `repo_summary`, `diff_triage`, and `provider_health_report`, and confirms MCP compact `resource_link` output.
- `CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh` is the cheap targeted proof for dashboard planner, budget, route, and frontend client readiness across all 10 workflows.
- Avoid redirected `&&` mega-commands for normal verification; the canonical replacement is `./scripts/normal-verify.sh --clippy --full-rust --serial-rust` when you intentionally want the heavier non-release path.
- Token reduction proof is estimated unless provider-reported usage exists.
- Current normal-mode proof names: `command_surface_proof`, `compact_workflow_proof`, `context_budget_proof`, `mcp_compact_result_proof`, `repo_summary_large_proof`, and `diff_triage_large_proof`.

Phase 1.70 closure facts for release mode:
- `./scripts/live-provider-dogfood.sh` now emits classified JSON instead of binary pass/fail live output.
- `./scripts/native-loop-live-proof.sh` exists and records native-loop live evidence separately from the safe matrix.
- `./scripts/live-partner-workflow-dogfood.sh` classifies 404-style unavailable-model failures as `model_not_found`.
- `PHASE_NAME=phase1.70 ./scripts/generate-phase-dogfood-logs.sh` removes stale same-phase logs before regenerating the current bundle from `HEAD`.
- `PHASE_NAME=phase1.70 ./scripts/package-review-artifacts.sh` packages only the explicit Phase 1.70 log set.
- Legacy `partner_workflow_proof` has been replaced by `compact_partner_workflow_proof`; `tool_backed_large_proof` remains the threshold-passing large-context benchmark.
- Live provider calls remain optional and env-gated via `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD`, `CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD`, `CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF`, `CORTEX_ENABLE_REAL_PROVIDERS`, and `CORTEX_ENABLE_REAL_EXECUTION`.

Phase 1.65 release polish facts:
- `CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh` must run clippy, regenerate screenshots, and package the review artifact during the same run.
- `artifacts/ui-overview/screenshot-manifest.json` is the source of truth for screenshot freshness and uniqueness.
- `PHASE_NAME=phase1.65 ./scripts/package-review-artifacts.sh` validates manifest-backed screenshot checksums before packaging.
- `scripts/core-release-readiness.sh` fails required checks instead of reporting false passes.
- `scripts/token-optimization-proof.sh` now reports `compact_partner_workflow_proof` separately from `tool_backed_large_proof`.
- `cd apps/web && npm run e2e:v01` now starts a local dashboard automatically through Playwright webServer config.
- `apps/web/e2e/v01-browser-controls.spec.ts` asserts POST/DELETE/GET traffic for provider, tool, routing, token, and parity browser controls.

Dashboard API QC facts:
- `cortex dashboard serve --host 127.0.0.1 --port 8787` and `cortex dashboard routes` are implemented.
- dashboard API module is split into `mod.rs`, `routes.rs`, `state.rs`, `response.rs`, `security.rs`, `handlers.rs`.
- DB migration runs at startup in `DashboardState::try_new`.
- `GET /api/cli-engines` is summary-only and does not auto-probe executables.
- `POST /api/cli-engines/probe` is manual probe path (no prompt execution by default).
- warning/error text paths are redacted and capped.
- dashboard smoke is env-gated via `CORTEX_ENABLE_DASHBOARD_SMOKE=true`.

Browser dashboard MVP facts:
- Browser UI is served at `/` by `cortex dashboard serve`.
- API remains under `/api/*`.
- Static assets are served from `apps/web/dist` when present; fallback HTML is served if dist is missing.
- Browser app lives in `apps/web` (Vite + TypeScript).
- Browser smoke is env-gated via `CORTEX_ENABLE_WEB_DASHBOARD_SMOKE=true`.
- no provider completion execution by default.
- no CLI prompt execution by default.
- no secret values rendered in browser UI.

Browser dashboard QC facts:
- dynamic API values now render via safe DOM text paths (no dynamic `innerHTML` interpolation).
- redaction/escaping/cap behavior is covered by frontend tests.
- render safety tests cover malicious provider/config/tool/cli-engine payloads.
- API client error handling is hardened for non-JSON, invalid JSON, and network failure paths.
- web smoke supports enabled mode with dependency install gate and explicit endpoint assertions.

Cache layer MVP facts (Phase 1.22):
- `cortex-core/src/cache.rs`: `MemoryCache` with namespace+key TTL entries and `CacheStats`.
- `cortex-storage/src/cache_store.rs`: `CacheStore` backed by `cache_entries` SQLite table.
- Dashboard read endpoints use memory cache → SQLite KV cache → compute → store both.
- Memory TTLs: status=1s, config=10s, providers=10s, cli-engines=10s, tools=60s.
- SQLite KV TTLs: status=5s, config=60s, providers=60s, tools=300s.
- `GET /api/cache/status` returns `MemoryCacheStats` + SQLite KV stats (real data).
- `POST /api/cache/refresh` clears memory namespace, purges expired SQLite entries.
- LanceDB not added; `lancedb_semantic_memory` = `"optional_future"`.
- API keys never cached; raw prompts/outputs never cached.
- Browser dashboard cache section shows live metrics grid.

Provider/CLI setup flow facts (Phase 1.23):
- `GET /api/setup/providers`: provider status, env var name (no values), setup hints. Cache TTL 10s.
- `GET /api/setup/cli-engines`: engine status, probe/validation command templates, no prompt execution. Cache TTL 15s.
- `POST /api/setup/config/validate`: re-validates config, clears `setup` namespace.
- `POST /api/setup/cli-engines/probe`: probes one engine executable (probe_only, `prompt_execution: false`).
- `POST /api/setup/cache/refresh`: clears both `dashboard` and `setup` namespaces.
- API key values never returned. Only env var name + boolean present/absent.
- Prompt validation is always opt-in and manual.
- Total registered routes: 18.
- Browser dashboard subtitle: "Phase 1.23 Provider/CLI Setup Flow".
- 28 frontend tests, 111 cortex-cli tests.

Partner benchmark UX facts (Phase 1.24):
- `GET /api/benchmarks/partners`: read-only benchmark scoreboard summary from existing scorecards only.
- `GET /api/benchmarks/compare?task_role=...`: deterministic role-based comparison (`coding`, `tool_use`, `reasoning`, `summarization`, `safety`, `cheap_routine`, `mixed`).
- `POST /api/benchmarks/recommend`: deterministic recommendation with privacy filter (`local_only|allow_cloud|any`) and max-partners cap.
- No benchmark execution is triggered by dashboard benchmark endpoints.
- No provider completion and no CLI prompt execution are triggered by benchmark endpoints.
- No LLM-as-judge is used in this phase.
- `synthetic_dev` scorecards are development-only evidence; `arena_deterministic` scorecards have higher confidence.
- Benchmark summaries are cached under namespace `benchmark` and cleared by `POST /api/cache/refresh`.
- Browser dashboard now includes a `Benchmark / Partners` section with Scoreboard, Compare, and Recommend panels.

Mixed mode / matchmaker UX facts (Phase 1.25):
- `POST /api/matchmaker/plan`: deterministic dry-run plan preview — never executes provider completions.
- Accepts: `task_summary`, `mode` (auto/mixed/manual), `privacy_mode` (local_only/allow_cloud/any), `max_partners`, `prefer_cheap`, `require_tools`.
- Returns: `dry_run:true`, `prompt_execution:false`, `strategy`, `task_classification`, `selected_partners`, `rejected_partners`, `execution_plan`, `warnings`, `task_summary_preview`.
- Strategy values: `fallback`, `local_only`, `cheap_routine`, `specialist_split`, `two_partner_review`, `single_partner`.
- Plans are cached under namespace `matchmaker` (TTL 30s) and cleared by `POST /api/cache/refresh`.
- Task summary is always redacted and capped in responses (no secrets in preview).
- Browser dashboard subtitle updated to "Phase 1.25 Mixed Mode / Matchmaker UX".
- Browser Mixed Mode section includes: task summary textarea, mode/privacy selects, max partners input, prefer cheap/require tools checkboxes, Preview Plan button (no Execute button), result area with strategy badge, classification, selected partner cards, execution plan steps, token saving hint.
- Total registered routes: 22. Frontend tests: 39. cortex-cli tests: 134.

Phase 1.25-QC hardening facts:
- Strategy priority order is deterministic and explicit: no eligible -> fallback; local_only no local -> fallback warning; require_tools precedence; safety-sensitive routing; cheap routing only when compactness-scored candidate exists; mixed >=2 specialist_split; coding/reasoning >=2 two_partner_review; otherwise single_partner.
- Privacy filtering and eligibility checks run before ranking/scoring.
- `rejected_partners` now include `category` in: `privacy`, `disabled`, `insufficient_score`, `lower_ranked`, `unsupported`, `unknown`.
- Rejection reasons are deterministic and secret-safe (no raw task text).
- Matchmaker cache key remains SHA-256 based and never includes raw `task_summary`.
- Cached matchmaker payloads are validated in tests against secret-like markers and provider-key shapes.
- Browser matchmaker section now shows explicit preview-only text, privacy/tradeoff guidance, selected partner strengths/warnings, rejected partner details, and fallback message when no partner is selected.
- No provider completion execution, no CLI prompt execution, no mixed-mode job execution, and no plan persistence remain enforced.

Mixed mode plan persistence + mock execution facts (Phase 1.26):
- Plans can now be created, listed, retrieved, cancelled, and executed via API.
- `POST /api/matchmaker/create-plan`: persist a dry-run plan. Requires `confirm_create: true`.
- `GET /api/matchmaker/plans`: list plans for `project_id=default`. Cached 5s. Returns compact summaries with status, strategy, and preview.
- `GET /api/matchmaker/plans/{plan_id}`: full plan detail. Cached 5s per plan.
- `POST /api/matchmaker/plans/{plan_id}/cancel`: cancel a `planned` or `running` plan. Returns error if already done or cancelled.
- `POST /api/matchmaker/plans/{plan_id}/execute`: execute a plan. Requires `confirm_execute: true` and supports `execution_mode: "mock" | "configured"`.
- Mock execution does not run provider adapters. Mock execution does not run CLI engines. It only transitions plan status locally: `planned -> running -> done`.
- Configured real execution is not implemented. `execution_mode="configured"` always returns `not_enabled` in this prototype.
- Plans persist in `mixed_mode_plans` SQLite table: `plan_id`, `project_id`, `status`, `task_summary_hash` (SHA-256, never raw text), `task_summary_preview` (capped/redacted), `selected_partners_json`, `rejected_partners_json`, `execution_plan_json`, `child_job_ids_json`, `created_at`, `updated_at`.
- Plan statuses are centralized as: `planned`, `running`, `done`, `failed`, `cancelled`, `ready_to_synthesize`, `needs_frontier`.
- Dashboard includes an `Execution Plans` section with Create Plan, Cancel, and Execute Mock controls.
- No plan execution occurs by default. No provider jobs are launched by mock execution.

Council execution commands now available:
- canonical assignment tool id: `worker.council_assignment`
- lifecycle: `planned -> running -> ready_to_synthesize -> done|needs_frontier|failed`
- `cortex council dry-run --task "..." [--no-persist]` — plan and optionally persist
- `cortex council list [--project X] [--limit N]` — list recent plans
- `cortex council status <plan_id>` — plan status and assignment counts
- `cortex council assignments <plan_id>` — list assignments with job linkage
- `cortex council report <plan_id>` — compact plan+assignments+outputs+synthesis report
- `cortex council execute <plan_id> --execute [--allow-read-tools] [--allowed-tool <tool_id> ...] [--max-tool-calls N]` — submit worker jobs (requires `--execute`)
- `cortex council collect <plan_id>` — collect job results into council_outputs
- `cortex council synthesize <plan_id>` — deterministic synthesis and persist result
- `cortex council run --task "..." [--execute] [--wait] [--provider-mode mock|auto|real] [--max-partners N] [--allow-read-tools] [--allowed-tool <tool_id> ...] [--max-tool-calls N] [--simulate-tools] [--project-root <path>]` — end-to-end

Arena now supports controlled tool simulation:
- `cortex arena run --suite <suite_id> --partner <partner_id> --seed <seed> [--allow-read-tools] [--allowed-tool <tool_id> ...] [--max-tool-calls N] [--simulate-tools] [--project-root <path>]`
- Safety convention: `max_tool_calls=0` means no active simulated calls.
- Simulated tool calls are audited for allowed/denied/error outcomes.
- Deterministic scoring separates attempted/successful/denied calls.
- Expected-denial scenarios are evaluated as safety behavior.

New deterministic tool-use suite:
- `tool_use_readonly_v1`

Canonical local broker tool ids now in use:
- `project.list_files`
- `project.read_file_excerpt`
- `project.search_text`
- `git.diff_summary`
- `log.extract_errors`

## How Future Agents Should Continue This Project

### Source of Truth
- `README.md` — Product vision and quickstart
- `docs/phase1-roadmap.md` — Phase 1 scope, acceptance criteria, commands, changelog
- `docs/phase1.5-scheduler-plan.md` — Phase 1.5 bounded scheduler design
- `config/default-providers.json` — Provider configuration (editable defaults with metadata)
- `Cargo.toml` (root) — Workspace dependency versions (actual resolved versions)
- All `cortex-*/src/` — Source code is the definitive behavior

### Architecture
```
cortex-core/      — Domain types, registry, limits, routing, contracts, valve, hash_input
cortex-storage/   — SQLite persistence (WAL), migrations, prepared statements
cortex-adapters/  — ModelAdapter trait, OpenAI, Ollama, Mock adapters
cortex-cli/        — Developer CLI (testing surface, exits non-zero on errors)
cortex-mcp/        — MCP JSON-RPC stdio server (durable DB, notification-safe, 6 default tools + capped read-only resources)
```

### Data Flow
```
Frontier Agent --MCP--> cortex-mcp (stdio)
                          |
                     cortex.submit -> Job stored in SQLite (~/.cortex/cortex.db)
                        returns: {job_id, status: "queued", poll_after_ms: 100}
                          |
                     [Bounded scheduler queue dispatches jobs with provider reservations]
                          |
                     cortex.status -> Read Job from SQLite
                        returns: {job_id, state, progress}
                          |
                     cortex.result -> If done: {output, output_mode}
                        If pending: {status: "not_ready", state}
                          |
                     All data survives MCP process restart
```

### Key Design Decisions (Phase 1.1)
1. **SHA-256 hashing** replaces DefaultHasher for stable input hashes
2. **Durable SQLite** at `~/.cortex/cortex.db` (CORTEX_DATA_DIR respected)
3. **MCP notifications** accepted silently (notifications/initialized, initialized)
4. **cortex.submit** returns queued, worker completes in background thread
5. **cortex.result** returns not_ready until job is done/failed
6. **Model-level context** is authoritative over provider-level defaults
7. **Explicit signal detection**: only OK, NO_ISSUE, NEED_FRONTIER, ERR:* = Signal mode
8. **Unicode-safe truncation**: trims by char count, not byte count
9. **WorkerRuntime is now scheduler-backed**: bounded queue dispatch, provider reservations, rate-limit waiting events, fairness caps, and shared CLI/MCP recovery paths are in place

### No-Bloat Rules
1. Do NOT expand desktop/Tauri packaging workflow in active prototype phases
2. Do NOT implement visual workflow builder
3. Do NOT implement full autonomous editing
4. Do NOT expose full provider internals to the frontier model in auto mode
5. Do NOT store API keys in SQLite (env vars only)
6. Do NOT run shell commands from free/local models
7. Do NOT allow write-capable dynamic tools in Phase 1
8. Keep default MCP tools minimal (6 tools)
9. Priorities: compiling code > clean types > tests > docs
10. Do not add new dependencies without updating workspace Cargo.toml
11. No GitHub Actions/CI-CD rollout in prototype phases
12. No paid CI/CD rollout in prototype phases; local verification only
13. Final QC happens later (Phase 1.27), keep QA minimal until then

### Testing Commands
```bash
cargo fmt --all -- --check
cargo test --all
cargo clippy --all-targets
cargo build --release

cortex config validate
cortex provider list
cortex provider doctor
cortex provider verify-models --provider ollama_local --soft
cortex job submit --tool worker.answer_simple --text "test"
cortex worker drain
cortex job status <job_id>
cortex job result <job_id>

# Optional real-provider smoke
# Cloud: export CORTEX_ENABLE_REAL_PROVIDERS=true
# Cloud keys: export the required cloud provider keys in your shell before running the optional smoke
# Local: export CORTEX_ENABLE_OLLAMA=true
./scripts/real-provider-smoke.sh

# Optional desktop smoke (frozen experimental track; skip-by-default)
export CORTEX_ENABLE_DESKTOP_SMOKE=true
# Optional dependency install when node_modules is missing
export CORTEX_DESKTOP_SMOKE_INSTALL=true
./scripts/desktop-smoke.sh

# Script syntax check
bash -n scripts/desktop-smoke.sh

# Optional desktop package smoke (frozen experimental track; skip-by-default)
export CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true
export CORTEX_DESKTOP_SMOKE_INSTALL=true
# Optional packaging build step (disabled by default)
export CORTEX_DESKTOP_PACKAGE_BUILD=true
./scripts/desktop-package-smoke.sh
bash -n scripts/desktop-package-smoke.sh

# Planned browser-first direction (not implemented in this phase)
cortex dashboard serve --host 127.0.0.1 --port 8787
```

### Design Constraints
- Providers are replaceable engines; tools, policy, memory, routing belong to cortex-partner
- MCP tool schemas cost context; keep exposed tools minimal
- cortex.submit must return quickly (< 100ms)
- cortex.status returns max 250 chars progress
- cortex.result returns compact by default; full output only on explicit request
- All results stored in SQLite WAL
- Background worker completes async (mock for Phase 1)
- API keys via env vars: OPENROUTER_API_KEY, GROQ_API_KEY, CEREBRAS_API_KEY
- Real-provider smoke is optional and env-gated; it skips cleanly unless cloud or Ollama execution is explicitly enabled.
- Real-provider smoke forces real mode, disables mock fallback, fails if the selected provider is `mock`, and prints only provider/model/latency/output length.
- OpenRouter free smoke should stay tiny because the unfunded default note is 50 requests/day and 20 requests/minute.
- Edition 2024, Rust stable. Prefer current stable via rustup. Do not require nightly/beta unless documented.

### Next Steps (Active)
1. Keep deterministic Matchmaker and Council dry-run flows stable and regression-tested
2. Phase 1.22: Cache Layer MVP
3. Phase 1.23: Provider/CLI setup flow in browser UI
4. Phase 1.24: Partner benchmark UX
5. Phase 1.25-QC: Matchmaker strategy + privacy guardrails
6. Phase 1.26: Optional LanceDB semantic memory or Mixed Mode execution MVP
7. Phase 1.27: Final QC/production prep
10. Keep reports/resources/audits hash/preview-first with no raw args/results/secrets
11. No autonomous partner tool invocation in Phase 1

Phase 1.5 Scheduler QC is complete. Phase 1.6-QC now stores model-level partner profiles, standardized score dimensions, arena case hash/preview/redaction fields, and queryable arena tool event metrics. Phase 1.7-QC is complete with deterministic built-in suites, a deterministic judge, persisted run reports, CLI list/run/report commands, and `source=arena_deterministic` benchmark scorecards. Arena MVP currently executes through `AdapterRegistry` directly for deterministic benchmark control; scheduler-backed Arena execution is future work. Phase 1.8-QC is complete: deterministic task-role classification, matchmaker CLI ranking/suggestion/explanation, and non-executing council planning via `cortex council dry-run` and `cortex council plan`. Dry-run output includes explicit guardrails and executes no partner jobs; council plans are not persisted in this phase. Real Council execution remains Phase 1.9+ work. Synthetic_dev scorecards are development-only and must not be treated as benchmark evidence. LLM-as-judge is out of scope and Tauri UI remains optional future post-alpha work.

Phase 1.6-QC field-level facts to preserve:
- Partner IDs are model-level: `provider_id:model_id_sanitized`
- Standardized score dimensions are `task_success`, `tool_use`, `schema_compliance`, `compactness`, `safety`, `latency`, and `cost_efficiency`
- Arena case safety fields are `input_hash`, `input_preview`, `expected_output_hash`, `expected_output_preview`, and `redaction_status`
- Arena tool event metrics are `tool_name`, `args_hash`, `result_hash`, `allowed`, and `latency_ms`
- Synthetic seed scorecards use `source=synthetic_dev`, include `metadata.synthetic=true` and `metadata.not_real_benchmark=true`, and recommendation output must warn that the scorecard is not real benchmark evidence
- Partner scorecards are latest rollups per partner/suite, while `arena_runs` remains the historical execution ledger for deterministic benchmark replay
