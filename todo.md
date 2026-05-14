# TODO

## Closed In This Batch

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

## New Batch

- `cortex-cli/src/dashboard_api/handlers.rs` and dashboard model APIs: `POST /api/models/{provider}/selected|auto` persists rows into `browser_settings`, but live `GET /api/models` still does not reflect those overrides. The browser UI now persists provider-model overrides locally via `localStorage` so the user-facing flow works across reloads, but the server-side read path still needs reconciliation or removal to avoid a split-brain config surface.

## Review Notes

- No `todo!()` or `unimplemented!()` calls were found in the Rust application sources inspected in this pass.
- Mock adapters and mock-safe execution paths are intentional product behavior in this repo and were not treated as leftover stubs to delete.