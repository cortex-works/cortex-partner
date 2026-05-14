# TODO

## Deferred Follow-up

- `cortex-storage/src/arena_runner.rs`: route arena execution through `WorkerScheduler` for quota and fairness parity with async job execution. The current inline adapter path is still marked as a Phase 1.8+ follow-up.
- `cortex-cli/src/main.rs`: split the 10k+ line command surface into domain modules so subcommand wiring, execution policy, dashboard entrypoints, and write-safety flows are reviewable and testable in smaller units.
- `cortex-mcp/src/handlers.rs`: split protocol types, request parsing, dispatch, resources, and tool handlers out of the 9k+ line monolith. The current file size makes boundary review harder than it should be.
- `cortex-cli/src/dashboard_api/handlers.rs`: extract shared provider/model resolution and cost-profile selection used by dashboard dry-run and real-execution endpoints to avoid drift between the two paths.
- `scripts/cleanup-generated-artifacts.sh`: consider optional flags for `.playwright-mcp` and local dependency caches only if the team wants fully disposable workspaces. They are intentionally left untouched in this pass because they may hold reusable local state or expensive installs.

## Review Notes

- No `todo!()` or `unimplemented!()` calls were found in the Rust application sources inspected in this pass.
- Mock adapters and mock-safe execution paths are intentional product behavior in this repo and were not treated as leftover stubs to delete.