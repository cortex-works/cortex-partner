# Phase 1.10-QC: Secure Local Tool Broker + Module Boundary Hardening

Superseded by Phase 1.11-QC for controlled invocation safety semantics. Phase 1.10-QC remains foundational; Phase 1.11-QC adds end-to-end simulated-call auditing, attempted/successful/denied score semantics, explicit `max_tool_calls=0` no-call behavior, and secret-leak regression coverage.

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

4. Hardened local read-only tool broker in core:
- canonical tool catalog: `project.list_files`, `project.read_file_excerpt`, `project.search_text`, `git.diff_summary`, `log.extract_errors`
- strict project-root canonicalization with traversal/symlink escape denial
- sensitive path denylist (`.env`, key material extensions, denied dirs)
- UTF-8 text-only file reads and capped output previews
- hardened `git.diff_summary` execution with timeout and compact summary payload

5. Hardened storage audit trail:
- `tool_invocations` now stores project-scoped, privacy-safe fields
- `ToolInvocationStore` supports insertion and project/recent listing
- no raw args or raw results persisted (hash/preview only)

6. Hardened council declaration pathway:
- `--allow-read-tools` enables declaration path only
- `--allowed-tool <tool_id>` allows explicit subsets
- `--max-tool-calls` defaults to `0` and must be explicitly raised
- assignment packet includes `tool_policy` block with max-call budget

7. Added secure read-only inspection surfaces:
- CLI:
  - `cortex tools list`
  - `cortex tools inspect <tool_id>`
  - `cortex tools run <tool_id> --project-root <path> --args-json <json>`
  - `cortex tools audit --project-id <id> --limit <n>`
- MCP resources (no new MCP tools):
  - `cortex://capabilities/local-readonly-tools`
  - `cortex://tools/audit/recent`
  - `cortex://council/<plan_id>/summary`

8. MCP resource safety hardening:
- no raw prompt/output/args/full file content exposure in resource payloads
- capped previews and hashes for operator-safe inspection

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
