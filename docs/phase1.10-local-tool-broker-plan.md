# Phase 1.10: Modular Council Engine + Local Tool Broker Groundwork

## Scope Completed

1. Modularized council engine logic out of `cortex-cli/src/main.rs` into focused modules:
- `cortex-cli/src/council/planner.rs`
- `cortex-cli/src/council/executor.rs`
- `cortex-cli/src/council/collector.rs`
- `cortex-cli/src/council/synthesizer.rs`
- `cortex-cli/src/council/reporter.rs`
- `cortex-cli/src/council/policy.rs`

2. Added Result Capsule groundwork for council outputs:
- collector persists excerpt-style metadata in `council_outputs.metadata_json`
- synthesizer consumes `metadata_json.synthesis_excerpt` when present, with safe fallback

3. Added assignment packet guardrails:
- `validate_council_assignment_job_packet` enforces compact return mode
- requires forbidden actions (`shell`, `write_files`, `delete_files`)
- enforces read-only namespace for `allowed_tools`

4. Added local read-only tool broker primitives in core:
- read-only catalog under `local.readonly.*`
- helper checks for read-only tool IDs
- groundwork execution hooks for safe local operations

5. Added storage audit trail:
- new SQLite table `tool_invocations`
- `ToolInvocationStore` supports insertion and plan/recent listing

6. Added council declaration pathway:
- `--allow-read-tools` flag for `cortex council execute` and `cortex council run`
- assignment packet includes `allowed_tools` declaration

7. Added read-only inspection surfaces:
- CLI:
  - `cortex tool list-readonly`
  - `cortex tool audit --limit <n>`
  - `cortex tool audit --plan-id <id> --limit <n>`
- MCP resources (no new MCP tools):
  - `cortex://capabilities/local-readonly-tools`
  - `cortex://tools/audit/recent`
  - `cortex://council/<plan_id>/summary`

## Safety Constraints Preserved

- No write-capable tool execution introduced
- No shell execution by worker models
- No API keys persisted in SQLite
- Existing council execute gating (`--execute`) remains enforced

## Verification

The phase was validated using:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
./scripts/cli-smoke.sh
./scripts/mcp-smoke.sh
```

All checks passed.
