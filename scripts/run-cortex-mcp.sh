#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LOG_DIR="$ROOT/logs"
LOG_FILE="${CORTEX_MCP_STDERR_LOG:-$LOG_DIR/cortex-mcp.stderr.log}"

mkdir -p "$LOG_DIR"

binary_is_fresh() {
  local candidate="$1"

  [[ -x "$candidate" ]] || return 1

  local source
  while IFS= read -r source; do
    [[ "$candidate" -nt "$source" ]] || return 1
  done < <(
    find \
      "$ROOT/cortex-mcp/src" \
      "$ROOT/cortex-core/src" \
      "$ROOT/cortex-storage/src" \
      "$ROOT/cortex-adapters/src" \
      "$ROOT/cortex-cli/src" \
      -type f -name '*.rs' -print
    printf '%s\n' \
      "$ROOT/Cargo.toml" \
      "$ROOT/Cargo.lock" \
      "$ROOT/cortex-mcp/Cargo.toml" \
      "$ROOT/cortex-core/Cargo.toml" \
      "$ROOT/cortex-storage/Cargo.toml" \
      "$ROOT/cortex-adapters/Cargo.toml" \
      "$ROOT/cortex-cli/Cargo.toml"
  )
}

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

if binary_is_fresh "$ROOT/target/release/cortex-mcp"; then
  exec "$ROOT/target/release/cortex-mcp" 2>>"$LOG_FILE"
fi

if binary_is_fresh "$ROOT/target/debug/cortex-mcp"; then
  exec "$ROOT/target/debug/cortex-mcp" 2>>"$LOG_FILE"
fi

if command -v cargo >/dev/null 2>&1; then
  cd "$ROOT"
  exec cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex-mcp -- 2>>"$LOG_FILE"
fi

echo "cortex-mcp launcher failed: no runnable binary and cargo not found" >&2
exit 1