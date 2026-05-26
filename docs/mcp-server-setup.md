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

## Real Validation (Required)

Run these from repo root:

```bash
./scripts/real-workflow-mcp.sh
./scripts/v0.1-mcp-acceptance.sh
./scripts/mcp-smoke.sh
```

Expected outcomes:

- `initialize` succeeds
- `tools/list` returns MCP tools
- `resources/list` and `resources/read` succeed
- safe tool calls return result payloads
- unknown tools return JSON-RPC errors
- secret-like markers do not leak in responses

## Troubleshooting

- If your client cannot connect, run `./scripts/run-cortex-mcp.sh` directly and confirm it starts.
- If protocol looks broken, ensure no wrapper script prints to stdout before JSON-RPC frames.
- If resources look empty, run a quick job through `cortex.submit` then read resources again.
- If real providers are desired, configure provider env keys and remove mock mode env overrides intentionally.

## Current Boundary

- MCP surface is read-first and metadata-focused for write-related capabilities.
- Write execution over repo paths remains disabled.
- Dry-run planning/status surfaces are available for safety visibility.