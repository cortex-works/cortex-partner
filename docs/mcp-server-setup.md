# MCP Server Setup

This guide configures Cortex Partner as a real MCP stdio server for editor clients.

## What You Need

- Rust stable toolchain
- Built `cortex-mcp` binary
- An MCP-capable client that supports stdio server launch (`command` + `args`)

## Build

```bash
cargo build --release --bin cortex-mcp
```

Launcher command (recommended):

```bash
./scripts/run-cortex-mcp.sh
```

The server speaks JSON-RPC over stdio. Keep stdout reserved for protocol traffic.

Why launcher mode:

- loads project `.env` automatically when present
- defaults provider routing to `auto`
- avoids hardcoding fixed MCP env values in client config
- keeps runtime behavior dynamic so browser setup can adjust effective config

## Recommended Env

Use `.env` for provider keys and gates (do not hardcode these in `mcp.json`):

```bash
cp .env.example .env
# edit .env
```

Optional local data dir override:

```bash
export CORTEX_DATA_DIR="$HOME/.cortex"
```

## Generic MCP Client Config

Use this shape in your MCP client config (adjust path for your machine):

```json
{
  "mcpServers": {
    "cortex-partner": {
      "type": "stdio",
      "command": "/absolute/path/to/cortex-partner/scripts/run-cortex-mcp.sh",
      "args": []
    }
  }
}
```

A ready-to-copy repo example also exists at `config/mcp-server.example.json`.

## Default Tool Surface

By default, `tools/list` advertises 14 tools so editor clients do not get flooded with low-level write-safety metadata:

- `cortex.submit`, `cortex.status`, `cortex.result`, `cortex.run`, `cortex.batch`, `cortex.resume_context`
- `cortex.write_plan_dry_run`, `cortex.write_executor_decision_dry_run`
- `project.files.list`, `project.files.read`, `project.search_text`, `project.git.status`, `project.git.diff_summary`, `cortex.provider.health`

Advanced write-safety metadata tools still exist and still work through direct `tools/call`. If a client or proof harness needs the full advanced surface, call `tools/list` with `{"include_hidden": true}` to recover the full 39-tool list.

## Real Validation (Required)

Run these from repo root:

```bash
./scripts/real-workflow-mcp.sh
./scripts/v0.1-mcp-acceptance.sh
./scripts/mcp-smoke.sh

# full end-to-end live/provider-backed MCP matrix
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/safe-run.sh --label mcp-tool-matrix --timeout 600 --log /tmp/mcp-tool-matrix.log -- \
  bash ./scripts/mcp-tool-matrix-proof.sh
```

Expected outcomes:

- `initialize` succeeds
- default `tools/list` returns the curated 14-tool surface
- `tools/list` with `include_hidden=true` returns the full 39-tool advanced surface
- `resources/list` and `resources/read` succeed
- safe tool calls return result payloads
- live `cortex.run`, `cortex.submit`, and `cortex.batch` complete against configured providers when real gates are enabled
- the matrix exercises every default advertised tool directly, then runs the hidden proof family for the remaining advanced metadata tools
- unknown tools return JSON-RPC errors
- secret-like markers do not leak in responses

If you maintain standalone proof harnesses for hidden metadata tools, call `tools/list` with `{"include_hidden": true}` before asserting hidden tool names. Default discovery intentionally stays curated for editor UX.

## Troubleshooting

- If your client cannot connect, run `./scripts/run-cortex-mcp.sh` directly and confirm it starts.
- If protocol looks broken, ensure no wrapper script prints to stdout before JSON-RPC frames.
- If MCP behavior does not match the latest source edits, rebuild or rerun through the launcher. The launcher prefers fresh binaries and falls back to `cargo run` when the compiled `cortex-mcp` is stale.
- If resources look empty, run a quick job through `cortex.submit` then read resources again.
- If real providers are desired, configure provider env keys and remove mock mode env overrides intentionally.

## Current Boundary

- MCP surface is read-first and metadata-focused for write-related capabilities.
- Default discovery is intentionally smaller than the full callable surface.
- Write execution over repo paths remains disabled.
- Dry-run planning/status surfaces are available for safety visibility.