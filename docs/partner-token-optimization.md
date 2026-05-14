# Partner Token Optimization Proof

Partner workflows now use compact dynamic tool result envelopes for large-context tasks instead of passing raw file, search, git, or provider-health output into model context.

## Compact Result Envelope

Each compact tool result includes:

- `tool_id`, `status`, and `kind`
- summary-first text
- capped `preview_lines` or `preview_text`
- `item_count`, `omitted_count`, `byte_count`, and `token_estimate`
- `resource_ref` / `resource_uri` when a larger source can be referenced instead of pasted
- compact `machine_data` for top hits/counts/status rows
- safety flags: `read_only=true`, `secret_scanned=true`, `raw_output_stored=false`

Raw full file contents are not included by default. File reads cap previews, search returns top hits with capped snippets, git status/diff are summarized, and provider health is represented as compact metadata. Safe compact resource URIs can be read back through MCP `resources/read`; `.env`, key material, traversal, and outside-project paths remain denied.

## Workflow Behavior

Large workflows use compact tools first, then build a budgeted context pack:

```bash
cargo run --bin cortex -- partner workflow --use-case repo_summary --mock-tools --compact --json
cargo run --bin cortex -- partner budget --workflow diff_triage --max-input-tokens 2000 --json
```

The JSON includes:

- `compact_tools_used`
- `compact_tool_results`
- `estimated_context_tokens`
- `raw_tool_tokens_avoided`
- `compact_context_pack`
- `budget_decision`
- `context_items_count`
- `omitted_items_count`
- `raw_context_avoided_tokens`
- `compact_context_tokens`
- `final_prompt_estimate_tokens`
- `savings_estimate_percent`
- `workflow_ready_for_model`
- `final_summary`
- `safety_status`

Small tasks may skip tools in hybrid mode when the tool path would add more context than it saves.

## Coding Workflow Planner

The partner planner turns a free-text task or explicit workflow id into a deterministic sidecar plan:

```bash
cargo run --bin cortex -- partner plan --text "summarize this repo and current git status" --json
cargo run --bin cortex -- partner plan --workflow diff_triage --json
```

Planner output includes `workflow_id`, `task_classification`, `mode`, `selected_tools`, `skipped_tools`, provider/model recommendation, `context_budget_tokens`, `estimated_input_tokens`, `expected_savings_tokens`, `safety_notes`, `reason`, and `next_actions`.

Supported workflows are `repo_summary`, `diff_triage`, `bug_investigation_readonly`, `failing_test_triage`, `code_search_and_explain`, `provider_health_report`, `release_readiness_check`, `docs_consistency_check`, `dependency_surface_review`, and `mcp_tool_audit`.

## Context Budget Manager

Context budgets prefer summaries, counts, hit metadata, and resource references over preview text. Lower-priority preview lines are omitted before whole items are dropped, and raw file/search output is never placed into the pack.

```bash
cargo run --bin cortex -- partner budget --workflow repo_summary --json
cargo run --bin cortex -- partner budget --workflow diff_triage --max-input-tokens 2000 --json
```

Budget output contains `ContextBudget`, `ContextBudgetDecision`, and `ContextPack` data. The decision records used tokens, omitted tokens, selected item ids, omitted item ids, omitted count, compression ratio, and reason.

## Budget-Aware Routing

AUTO/HYBRID routing now considers the compact context budget before recommending a provider:

```bash
cargo run --bin cortex -- partner route --workflow repo_summary --json
cargo run --bin cortex -- partner route --workflow diff_triage --json
cargo run --bin cortex -- partner route --workflow provider_health_report --json
```

Repository-heavy workflows prefer `ollama/qwen3.5:4b` when usable, with Groq as the healthy cloud fallback. Candidates are rejected or demoted when recent evidence says `rate_limited`, `model_not_found`, `unsupported_tools`, missing key, or unstable `openrouter/free`.

The browser dashboard mirrors this planner, budget, and route data in a read-only `Partner Planner Readiness` panel so you can inspect omitted items, compact budgets, selected providers, and fallback chains without running live providers or real tasks. The same panel now includes a local `Partner Memory Context` card that stores the compact workflow pack into SQLite and queries bounded capsule hits by `project_id` plus query text. The panel also includes a `Planner Proof Status` card with the normal-mode proof commands for planner/API/browser/MCP readiness.

## Dashboard Guardrails

The dashboard now exposes browser-local planner guardrails so operators can tune overflow prevention without changing server defaults or enabling write-capable behavior. These settings are stored in `localStorage` and only affect the read-only planner, budget, and route inspection calls.

The UI has two tiers: common presets for routine use (`Workflow defaults`, `Token saver`, `Balanced`, and `Deep context`) and advanced tuning for explicit numeric overrides.

Available guardrails:

- `max_input_tokens`: hard cap for the planner input budget before routing.
- `reserved_output_tokens`: headroom held back for the eventual model response.
- `tool_context_budget`: cap for compact tool-derived context before routing or prompt assembly.
- `max_context_items`: upper bound on how many compact items survive packing.
- `max_preview_lines`: upper bound on preview text per compact item.

This follows the intended overflow-control order:

1. cap total input budget early
2. reserve output headroom before model selection
3. constrain tool-context share separately from the full prompt budget
4. drop preview detail before dropping whole context items
5. keep operator overrides local/read-only until a stronger persisted policy surface is intentionally designed

For browser/API inspection, the same values can be passed as query parameters to `GET /api/partner/plan`, `GET /api/partner/budget`, and `GET /api/partner/route`. This keeps the dashboard aligned with the CLI planner surfaces while avoiding raw-context expansion.

The longer-term context-expansion plan is tracked in `docs/context-fabric-roadmap.md`.

The first Context Fabric command is available as:

```bash
cortex context pack --workflow diff_triage --max-tokens 2500 --project-id default --json
cortex context ingest --workflow diff_triage --max-tokens 2500 --project-id default --json
cortex context query --text "context capsule" --project-id default --limit 5 --json
```

`context pack` returns a handle-oriented pack with selected capsules, omitted refs, token budget trace, and safety metadata derived from the existing compact workflow pack.

`context ingest` persists the selected capsules into the local SQLite context store, and `context query` reads back bounded ranked hits from that store without expanding raw tool output.

For browser/API inspection, the same flow is available through `POST /api/context/ingest` and `GET /api/context/query`, and the dashboard panel keeps the query bounded with a local hit-limit control.

## Benchmark Truth

The benchmark now measures actual compact partner workflow behavior:

```bash
cargo run --bin cortex -- partner benchmark-tokens \
  --scenario repo_summary_large \
  --use-tools \
  --large \
  --partner-workflow \
  --json
```

Reported fields include:

- `baseline_input_tokens`
- `compact_workflow_input_tokens`
- `raw_tool_context_tokens`
- `compact_tool_context_tokens`
- `avoided_tool_context_tokens`
- `output_tokens_estimate`
- `total_tokens_estimate`
- `input_reduction_percent`
- `total_reduction_percent`
- `compact_tool_results_used`
- `compact_partner_workflow_proof`
- `tool_backed_large_proof`

Token values are estimates based on local character-count heuristics and compact envelope sizes unless a provider reports usage. The benchmark does not fake provider-measured tokens.

## Current Proof Status

`./scripts/partner-command-surface-proof.sh` validates the `partner plan`, `partner budget`, `partner route`, and `partner workflow` JSON surfaces with no live provider requirement.

`./scripts/token-optimization-proof.sh` now expects:

- `compact_workflow_proof: PASS`
- `context_budget_proof: PASS`
- `mcp_compact_result_proof: PASS`
- `repo_summary_large_proof: PASS`
- `diff_triage_large_proof: PASS`
- input reduction >= 25% for large compact workflow context
- total reduction >= 10% when the output estimate is included

Current normal-mode proof checks both `repo_summary_large` and `diff_triage_large` on local estimates. `./scripts/partner-context-budget-proof.sh` also validates all ten planner workflows, budgeted context packs, budget-aware routes, and one cheap MCP compact call.

For the dashboard-side view of the same data, use `./scripts/normal-verify.sh --fast --serial-rust`, `CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh`, `CORTEX_BIN=target/debug/cortex ./scripts/dashboard-context-api-proof.sh`, or `./scripts/dashboard-planner-browser-proof.sh`. All keep the planner panel read-only and avoid live provider calls while the latter two also prove the memory-context store/query path.

For safe compact MCP readback, use `CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh`. It validates that returned compact `resource_link` URIs can be read through `resources/read`, remain bounded/redacted, and still deny `.env` plus traversal paths.

`./scripts/partner-context-budget-proof.sh` now starts from the command-surface baseline, proves the `diff_triage --max-input-tokens 2000` override, checks routes for `repo_summary`, `diff_triage`, and `provider_health_report`, and confirms MCP compact `resource_link` output. `./scripts/token-optimization-proof.sh` mirrors the budget override and three-route checks while benchmarking large scenarios.

## MCP Behavior

MCP dynamic `tools/call` responses return compact outputs by default:

- first content item: concise summary text
- second content item: `resource_link` only when a larger source URI has safe `resources/read` backing
- final text content item: compact JSON envelope
- `structuredContent`: compact machine-readable envelope
- `compact_result`: machine-readable envelope
- optional `resource_links` for referenced larger context

Dynamic tools in `tools/list` also advertise compact `outputSchema` metadata so clients can consume the bounded result shape directly. Safe backed URIs now cover file previews, directory listings, search results, git status, git diff summary, and provider health.

MCP dynamic tools remain read-only and capped. Write tools, shell execution, raw full file dumps, dashboard Execute Real, and API key exposure remain disabled.