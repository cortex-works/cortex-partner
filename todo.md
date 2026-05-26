# TODO

## Closed In This Batch

- `cortex-adapters/src/registry.rs`, `scripts/run-cortex-mcp.sh`, `scripts/real-provider-smoke.sh`, and `scripts/mcp-tool-matrix-proof.sh`: real/provider-backed MCP execution now survives blocked adapters, the launcher avoids stale compiled binaries, and the repo has one end-to-end MCP matrix proof for the curated default surface plus the hidden advanced surface.
- `README.md`, `docs/install.md`, and `docs/mcp-server-setup.md`: MCP docs now describe the 14-tool default discovery surface, the `include_hidden=true` escape hatch for the full 39-tool surface, and the full live/provider-backed matrix proof command.
- `cortex-cli/src/main.rs`: partner/provider/matchmaker helper-only support code moved into `partner_support.rs`, `provider_support.rs`, and `matchmaker_support.rs`, leaving the entrypoint as orchestration-only wiring.
- `cortex-mcp/src/handlers.rs`: the remaining write-safety/status handler family now lives in `cortex_handlers/write_tools.rs`, so MCP review no longer depends on one oversized inline handler slice.
- `README.md`, `docs/install.md`, and `docs/alpha-user-guide.md`: usage docs were refreshed against the current CLI help surface, provider ids, alpha boundaries, and first-run commands.
- `cortex-storage/src/arena_runner.rs`: arena execution now routes through `WorkerScheduler` when the CLI constructs a scheduler-backed runner, preserving quota and fairness checks without dropping `tool_calls`.
- `cortex-cli/src/dashboard_api/handlers.rs`: shared dashboard execution provider/model/cost resolution now lives in `dashboard_api/real_execution.rs`.
- `scripts/cleanup-generated-artifacts.sh`: optional cleanup flags now cover `.playwright-mcp` state and local dependency caches when the operator explicitly opts in.
- `cortex-cli/src/main.rs`: arena command handling moved into `cortex-cli/src/arena_cli.rs`, reducing one command-surface slice out of the main CLI monolith.
- `cortex-mcp/src/handlers.rs`: MCP protocol/server scaffolding moved into `cortex-mcp/src/handlers/protocol.rs` and `cortex-mcp/src/handlers/server.rs`.
- `cortex-cli/src/main.rs`: `partner`, `provider`, and `matchmaker` execution branches now live in dedicated CLI modules, so the entrypoint no longer owns those command bodies directly.
- `cortex-cli/src/arena_cli.rs`: arena runtime bootstrap now goes through a reusable `ArenaExecutionContext`, removing duplicate registry setup from the routed execution path.
- `cortex-mcp/src/handlers.rs`: request dispatch, resource entrypoints, and the read-only job tool handlers now live in dedicated `cortex_handlers` submodules, reducing the remaining monolith to narrower handler families.
- `cortex-cli/src/dashboard_api/handlers.rs`, `cortex-cli/src/partner_workflow.rs`, `cortex-cli/src/token_bench.rs`, and `apps/web/src/dashboard_ui.ts`: dashboard partner readiness now exposes real token-report data plus browser-local planner guardrails for max input, reserved output, tool context budget, context item count, and preview line caps; `GET /api/models` also now reflects persisted browser model overrides, removing the old split-brain read path.
- `apps/web/src/dashboard_ui.ts` and `docs/context-fabric-roadmap.md`: partner planner guardrails now have common-user presets plus advanced numeric tuning, and the Context Fabric roadmap captures the next must-have modules for context expansion, paging, retrieval, evidence, routine workers, telemetry, and evaluator coverage.
- `cortex-core/src/context_capsule.rs`, `cortex-cli/src/main.rs`, `cortex-storage/src/schema.rs`, and `scripts/context-capsule-proof.sh`: Context Fabric Batch V now has a capsule/pack/trace contract, `cortex context pack` CLI output, base SQLite context tables, and proof coverage for handle-oriented selected capsules and safety metadata.
- `cortex-cli/src/context_cli.rs`, `cortex-cli/src/main.rs`, `cortex-storage/src/db.rs`, and `scripts/context-store-proof.sh`: Context Fabric Batch W now has local `cortex context ingest/query` commands, pack persistence into `context_items`/`context_packs`, bounded query ranking, and proof coverage for ingest-to-query roundtrips.
- `cortex-storage/src/schema.rs` and `cortex-storage/src/db.rs`: `context_items` now persist first-class `origin_item_id`, `workflow_id`, and `source_namespace` metadata with migration-safe backfill helpers and storage tests covering the new identity fields.
- `apps/web/src/dashboard_ui.ts`, `apps/web/src/partner_planner_views.ts`, `apps/web/src/partner_planner_context_memory.ts`, and `apps/web/src/partner_planner_proof.ts`: Partner Planner Readiness rendering now delegates plan/budget/route cards, memory-context interactions, and proof status content to dedicated view modules so the dashboard shell stays focused on orchestration/state wiring.
- `docs/mcp-server-setup.md`, `docs/install.md`, `README.md`, and `config/mcp-server.example.json`: added a real-world MCP server setup path (stdio launch config + acceptance scripts) so production-style MCP client wiring is documented and reproducible.
- `docs/` historical cleanup: removed obsolete alpha-release/archive/research snapshots that were no longer part of active operations and updated downstream references (`RELEASE_NOTES.md`, `docs/publish-decision-packet.md`, `docs/release-candidate-readiness.md`, `docs/final-verification-matrix.md`, and `scripts/release-preflight-check.sh`) to `docs/release-notes-template.md`.
- `scripts/*.sh` and `scripts/run-cortex-mcp.sh`: cargo fallbacks now resolve through repo-root manifest paths instead of caller cwd-sensitive defaults, and the remaining string-form parity scripts now use array-based command invocations so quoted manifest arguments stay valid.
- `scripts/proof-bootstrap.sh`, the MCP proof suite, and `scripts/mcp-tool-matrix-proof.sh`: MCP proof bootstrap now resolves CLI and MCP launch paths through one shared helper, the live matrix still passes end-to-end with real providers, and hidden-surface boundary proofs now request `include_hidden=true` instead of assuming advanced metadata tools appear in curated default discovery.
- `apps/web/package-lock.json`, `apps/desktop/package-lock.json`, and `apps/desktop/src/onboarding_helpers.ts`: semver-safe npm updates were applied and validated with `npm run check` in both apps, and duplicate desktop provider-help keys that stricter TypeScript now rejects were removed.

## New Batch

- `apps/web` and `apps/desktop`: major frontend toolchain upgrades remain unscheduled work. Current manifests are still behind latest majors (`TypeScript 6`, `Vite 8`, `Vitest 4`, `jsdom 29` for web), so production-grade dependency refresh needs a dedicated compatibility batch instead of blind range bumps.
- Rust workspace dependencies: run a dedicated Rust dependency audit/update batch with explicit tooling and full verification instead of blind `Cargo.lock` churn, then document the supported upgrade policy.

## Review Notes

- No `todo!()` or `unimplemented!()` calls were found in the Rust application sources inspected in this pass.
- Mock adapters and mock-safe execution paths are intentional product behavior in this repo and were not treated as leftover stubs to delete.
- Bad practice fixed: docs lifecycle was relying on version-specific release-draft files, which created stale references during cleanup; release-draft references now point to the stable `docs/release-notes-template.md` anchor.
- Bad practice fixed: hidden-surface MCP proofs were drifting against curated default discovery by asserting advanced tool names from plain `tools/list`; those proofs now request `include_hidden=true`, which matches the current contract and avoids false failures.
- Bad practice found: the frontend apps are still on older major toolchain lines, so “update everything to latest” now requires a deliberate compatibility or migration batch rather than semver-safe patch updates alone.