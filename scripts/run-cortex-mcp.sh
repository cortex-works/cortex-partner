#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Load project .env when present so MCP server can read provider keys and gates.
if [[ -f "$ROOT/.env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source "$ROOT/.env"
  set +a
fi

# Keep provider mode dynamic by default; callers can still override externally.
export CORTEX_PROVIDER_MODE="${CORTEX_PROVIDER_MODE:-auto}"
export CORTEX_MCP_PROVIDER_MODE="${CORTEX_MCP_PROVIDER_MODE:-auto}"

if [[ -x "$ROOT/target/release/cortex-mcp" ]]; then
  exec "$ROOT/target/release/cortex-mcp"
fi

if [[ -x "$ROOT/target/debug/cortex-mcp" ]]; then
  exec "$ROOT/target/debug/cortex-mcp"
fi

if command -v cargo >/dev/null 2>&1; then
  cd "$ROOT"
  exec cargo run --quiet --bin cortex-mcp --
fi

echo "cortex-mcp launcher failed: no runnable binary and cargo not found" >&2
exit 1