# MCP Server Setup

This guide configures Cortex Partner as an MCP stdio server for editor clients.

## What You Need

- Rust stable toolchain
- built `cortex-mcp` binary
- an MCP-capable client that supports stdio launch (`command` + `args`)

## Build The Server

```bash
cargo build --release --bin cortex-mcp
```

Recommended launcher command:

```bash
./scripts/run-cortex-mcp.sh
```

The launcher is preferred because it loads `.env` automatically, keeps provider routing dynamic, and avoids stale hardcoded binary paths.

## Recommended Environment

Use `.env` for provider keys and execution gates.

```bash
cp .env.example .env
# edit .env
source .env
```

Optional local data directory override:

```bash
export CORTEX_DATA_DIR="$HOME/.cortex"
```

## Generic MCP Client Config

Use this shape in your MCP client config and replace the path for your machine:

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

## What The Client Sees By Default

By default, `tools/list` returns a curated 14-tool surface so editor clients do not get flooded with low-level metadata.

Default tools include:

- `cortex.submit`, `cortex.status`, `cortex.result`, `cortex.run`, `cortex.batch`, `cortex.resume_context`
- `cortex.write_plan_dry_run`, `cortex.write_executor_decision_dry_run`
- `project.files.list`, `project.files.read`, `project.search_text`, `project.git.status`, `project.git.diff_summary`, `cortex.provider.health`

Advanced metadata-only tools still exist and can be recovered with `include_hidden=true` when a client explicitly needs them.

## First Use

After your editor client is configured:

1. start the server through the configured stdio launcher
2. confirm `tools/list` succeeds
3. try a safe read-only call such as `project.files.list` or `project.files.read`
4. if you want provider-backed runtime behavior, configure provider keys in `.env`

## Current Safety Boundary

- MCP is read-first and metadata-focused for write-related capabilities.
- Default discovery is intentionally smaller than the full callable surface.
- Repository write execution remains disabled.
- Dry-run planning and status surfaces are available for visibility only.

## Troubleshooting

- If the client cannot connect, run `./scripts/run-cortex-mcp.sh` directly and confirm it waits for stdio input.
- If the client behavior does not match the latest source, rebuild `cortex-mcp` and reconnect.
- If resources look empty, run a local job first and then refresh the MCP client.
- If you want real provider behavior, configure provider env keys and enable the real-provider gates before reconnecting.
