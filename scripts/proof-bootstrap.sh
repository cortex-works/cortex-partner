#!/usr/bin/env bash

resolve_cortex_bin() {
  local root="$1"

  CORTEX_BIN_RESOLVED=""
  if [[ -n "${CORTEX_BIN:-}" ]]; then
    if [[ "$CORTEX_BIN" = /* ]]; then
      CORTEX_BIN_RESOLVED="$CORTEX_BIN"
    else
      CORTEX_BIN_RESOLVED="$root/$CORTEX_BIN"
    fi
  fi

  if [[ -n "$CORTEX_BIN_RESOLVED" && -x "$CORTEX_BIN_RESOLVED" ]]; then
    BIN=("$CORTEX_BIN_RESOLVED")
    BIN_MODE="CORTEX_BIN mode: $CORTEX_BIN_RESOLVED"
  else
    BIN=(cargo run --quiet --manifest-path "$root/Cargo.toml" --bin cortex --)
    BIN_MODE="cargo-run mode: cargo run --quiet --manifest-path $root/Cargo.toml --bin cortex --"
  fi
}

mcp_companion_is_fresh() {
  local root="$1"
  local candidate="$2"
  shift 2

  [[ -x "$candidate" ]] || return 1
  [[ "$candidate" -nt "$root/cortex-mcp/src/main.rs" ]] || return 1
  [[ "$candidate" -nt "$root/cortex-mcp/src/handlers.rs" ]] || return 1

  local rel_path
  for rel_path in "$@"; do
    [[ "$candidate" -nt "$root/$rel_path" ]] || return 1
  done
}

resolve_cortex_mcp_cmd() {
  local root="$1"
  shift

  if [[ -n "${CORTEX_BIN_RESOLVED:-}" && -x "${CORTEX_BIN_RESOLVED}" ]]; then
    local cortex_bin_dir
    local candidate
    cortex_bin_dir=$(cd -- "$(dirname -- "${CORTEX_BIN_RESOLVED}")" && pwd)
    candidate="$cortex_bin_dir/cortex-mcp"
    if mcp_companion_is_fresh "$root" "$candidate" "$@"; then
      MCP_CMD=("$candidate")
      MCP_MODE="CORTEX_BIN companion mode: $candidate"
      return
    fi

    MCP_CMD=(cargo run --quiet --manifest-path "$root/Cargo.toml" --bin cortex-mcp --)
    MCP_MODE="cargo-run fallback mode: cargo run --quiet --manifest-path $root/Cargo.toml --bin cortex-mcp --"
    return
  fi

  MCP_CMD=(cargo run --quiet --manifest-path "$root/Cargo.toml" --bin cortex-mcp --)
  MCP_MODE="cargo-run mode: cargo run --quiet --manifest-path $root/Cargo.toml --bin cortex-mcp --"
}