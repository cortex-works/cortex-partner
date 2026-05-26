#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LOG_DIR="$ROOT/logs"
LOG_FILE="${CORTEX_MCP_STDERR_LOG:-$LOG_DIR/cortex-mcp.stderr.log}"

mkdir -p "$LOG_DIR"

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
  exec "$ROOT/target/release/cortex-mcp" 2>>"$LOG_FILE"
fi

if [[ -x "$ROOT/target/debug/cortex-mcp" ]]; then
  exec "$ROOT/target/debug/cortex-mcp" 2>>"$LOG_FILE"
fi

if command -v cargo >/dev/null 2>&1; then
  cd "$ROOT"
  exec cargo run --quiet --bin cortex-mcp -- 2>>"$LOG_FILE"
fi

echo "cortex-mcp launcher failed: no runnable binary and cargo not found" >&2
exit 1