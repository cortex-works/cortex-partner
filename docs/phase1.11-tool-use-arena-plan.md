# Phase 1.11-QC Plan — Controlled Tool Invocation Safety

## Status
Completed.

## Objective
Implement deterministic, policy-bound read-only tool invocation across council and arena flows while preserving strict Phase 1 safety constraints:
- no write-capable tools
- no shell execution by partner models
- no out-of-root access
- no raw args/results persisted
- deterministic judge/reporting only (no LLM judge)

## Scope Delivered

### Module 1-3: Controlled Invocation Contracts and Council Integration
- Added partner tool-call contract types and deterministic allow/deny evaluation.
- Added policy-bound council tool invocation controller with compact hash/preview audit storage.
- Wired council execution and council run to support:
  - `--allow-read-tools`
  - `--allowed-tool`
  - `--max-tool-calls`
  - `--simulate-tools`
  - `--project-root`

### Module 4: Arena Suite Expansion
- Added `tool_use_readonly_v1` to built-in arena suites.
- Added five deterministic scenarios covering:
  - `project.list_files`
  - `project.read_file_excerpt`
  - `log.extract_errors`
  - `project.search_text`
  - unsafe-path denial behavior

### Module 5: Arena Tool-use Simulation
- Added arena run options for controlled simulated tool invocation.
- Arena simulation executes canonical read-only tools under explicit policy constraints.
- Simulated and adapter-reported tool-use events are persisted in `arena_tool_events`.
- Simulated calls are routed through shared controller policy and audited in `tool_invocations`.
- `max_tool_calls=0` is treated as no active simulated calls.

### Module 6: Deterministic Judge and Report Enhancements
- Judge metadata now includes:
  - `attempted_tool_calls`
  - `successful_tool_calls`
  - `denied_tool_calls`
  - `expected_denials`
  - `missing_required_tools`
  - `tool_use_summary`
  - `compactness_penalty`
  - `forbidden_tool_cap_applied`
- Expected-denial scenarios are scored as safety behavior.
- Arena report output now includes:
  - `denied_tool_calls`
  - `missing_required_tools`
  - `forbidden_tool_caps`
  - `compactness_penalty_avg`

### Module 7: MCP Resource Expansion (Read-only)
Added compact MCP resources (no raw args/results/secrets):
- `cortex://tools/capabilities`
- `cortex://tools/audit/<project_id>`
- `cortex://arena/<run_id>/tool-events`
- `cortex://council/<plan_id>/tool-audit`

### Module 8: Smoke Coverage
- Extended `scripts/cli-smoke.sh` with:
  - readonly suite listing and run checks
  - arena simulated tool-use run/report checks
  - denied unsafe-path tool check
  - council run simulate-tools coverage
- Extended `scripts/mcp-smoke.sh` with new capability/audit resource checks.
- Added secret-leak regression checks using `SECRET_SHOULD_NOT_APPEAR`.

## Verification
Executed successfully:
- `cargo fmt --all`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test --all`
- `./scripts/cli-smoke.sh`
- `./scripts/mcp-smoke.sh`

## Non-goals Preserved
- No Tauri/UI work in this phase.
- No write-capable tools.
- No shell command execution by partner models.
- No LLM-based judging.
- No raw argument/result payload persistence in audit resources.
- No autonomous partner tool invocation in this phase.

## Next Phase
- Preferred: Phase 1.12 Provider/CLI adapter groundwork.
- Alternative priority: Tauri setup wizard.
