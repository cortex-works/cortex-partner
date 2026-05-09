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

Raw full file contents are not included by default. File reads cap previews, search returns top hits with capped snippets, git status/diff are summarized, and provider health is represented as compact metadata. `.env`, key material, and outside-project paths remain denied.

## Workflow Behavior

Large workflows use compact tools first:

```bash
cargo run --bin cortex -- partner workflow --use-case repo_summary --mock-tools --compact --json
```

The JSON includes:

- `compact_tools_used`
- `compact_tool_results`
- `estimated_context_tokens`
- `raw_tool_tokens_avoided`
- `final_summary`
- `safety_status`

Small tasks may skip tools in hybrid mode when the tool path would add more context than it saves.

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

`./scripts/token-optimization-proof.sh` now expects:

- `compact_partner_workflow_proof: PASS` or `PARTIAL` with a clear reason
- `tool_backed_large_proof: PASS`
- input reduction >= 25% for large compact workflow context
- total reduction >= 10% when the output estimate is included

Current normal-mode proof for `repo_summary_large` reports both compact workflow and tool-backed large proofs as `PASS` on local estimates.

## MCP Behavior

MCP dynamic `tools/call` responses return compact outputs by default:

- first content item: concise summary text
- second content item: compact JSON envelope
- `compact_result`: machine-readable envelope
- optional `resource_links` for referenced larger context

MCP dynamic tools remain read-only and capped. Write tools, shell execution, raw full file dumps, dashboard Execute Real, and API key exposure remain disabled.