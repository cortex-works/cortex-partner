# TODO

## Closed In This Batch

- `cortex-storage/src/arena_runner.rs`: arena execution now routes through `WorkerScheduler` when the CLI constructs a scheduler-backed runner, preserving quota and fairness checks without dropping `tool_calls`.
- `cortex-cli/src/dashboard_api/handlers.rs`: shared dashboard execution provider/model/cost resolution now lives in `dashboard_api/real_execution.rs`.
- `scripts/cleanup-generated-artifacts.sh`: optional cleanup flags now cover `.playwright-mcp` state and local dependency caches when the operator explicitly opts in.
- `cortex-cli/src/main.rs`: arena command handling moved into `cortex-cli/src/arena_cli.rs`, reducing one command-surface slice out of the main CLI monolith.
- `cortex-mcp/src/handlers.rs`: MCP protocol/server scaffolding moved into `cortex-mcp/src/handlers/protocol.rs` and `cortex-mcp/src/handlers/server.rs`.

## New Batch

- `cortex-cli/src/main.rs`: continue extracting `partner`, `provider`, and `matchmaker` execution branches into dedicated modules. Arena is separated now, but the remaining command surface is still too large for review-grade locality.
- `cortex-mcp/src/handlers.rs`: continue extracting request dispatch groups, resource readers, and tool handlers out of `cortex_handlers`. Protocol/server split is in place, but the dispatch body is still too dense.
- `cortex-cli/src/arena_cli.rs`: replace the inline second `open_db()` + `runtime_registry()` setup with a reusable arena execution context or scheduler factory so routed arena runs do not duplicate runtime bootstrap work.

## Review Notes

- No `todo!()` or `unimplemented!()` calls were found in the Rust application sources inspected in this pass.
- Mock adapters and mock-safe execution paths are intentional product behavior in this repo and were not treated as leftover stubs to delete.