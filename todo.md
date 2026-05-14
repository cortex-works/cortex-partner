# TODO

## Closed In This Batch

- `cortex-storage/src/arena_runner.rs`: arena execution now routes through `WorkerScheduler` when the CLI constructs a scheduler-backed runner, preserving quota and fairness checks without dropping `tool_calls`.
- `cortex-cli/src/dashboard_api/handlers.rs`: shared dashboard execution provider/model/cost resolution now lives in `dashboard_api/real_execution.rs`.
- `scripts/cleanup-generated-artifacts.sh`: optional cleanup flags now cover `.playwright-mcp` state and local dependency caches when the operator explicitly opts in.
- `cortex-cli/src/main.rs`: arena command handling moved into `cortex-cli/src/arena_cli.rs`, reducing one command-surface slice out of the main CLI monolith.
- `cortex-mcp/src/handlers.rs`: MCP protocol/server scaffolding moved into `cortex-mcp/src/handlers/protocol.rs` and `cortex-mcp/src/handlers/server.rs`.
- `cortex-cli/src/main.rs`: `partner`, `provider`, and `matchmaker` execution branches now live in dedicated CLI modules, so the entrypoint no longer owns those command bodies directly.
- `cortex-cli/src/arena_cli.rs`: arena runtime bootstrap now goes through a reusable `ArenaExecutionContext`, removing duplicate registry setup from the routed execution path.
- `cortex-mcp/src/handlers.rs`: request dispatch, resource entrypoints, and the read-only job tool handlers now live in dedicated `cortex_handlers` submodules, reducing the remaining monolith to narrower handler families.

## New Batch

- `cortex-cli/src/main.rs`: helper-only partner/provider/matchmaker support code still sits in the entrypoint module after branch extraction; move the remaining helper slices into shared support modules so `main.rs` becomes orchestration-only.
- `cortex-mcp/src/handlers.rs`: write-safety/status tool families are still inline under `cortex_handlers`; split the remaining handler groups into cohesive submodules so MCP review no longer depends on one oversized file.

## Review Notes

- No `todo!()` or `unimplemented!()` calls were found in the Rust application sources inspected in this pass.
- Mock adapters and mock-safe execution paths are intentional product behavior in this repo and were not treated as leftover stubs to delete.