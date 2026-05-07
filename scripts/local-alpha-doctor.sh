#!/usr/bin/env bash
# Cortex Partner v0.1 Local Alpha — Environment Doctor
# Safe to run. No provider calls. No secrets printed.

set -euo pipefail

echo "=== Cortex Partner v0.1 Local Alpha Doctor ==="
echo ""

pass()  { echo "  ✓ $1"; }
warn()  { echo "  ⚠ $1"; }
fail()  { echo "  ✗ $1"; }

# Rust
if command -v cargo >/dev/null 2>&1; then
  pass "Rust/cargo: $(cargo --version | head -1)"
else
  fail "Rust/cargo not found. Install via https://rustup.rs"
fi

# Node (optional)
if command -v node >/dev/null 2>&1; then
  pass "Node.js: $(node --version) (optional)"
else
  warn "Node.js not found (optional, for web dashboard frontend)"
fi

# Build
echo ""
echo "--- Build ---"
if cargo check --workspace >/dev/null 2>&1; then
  pass "cargo check --workspace"
else
  fail "cargo check failed"
fi

# Config
echo ""
echo "--- Config ---"
if cargo run --bin cortex -- config validate >/dev/null 2>&1; then
  pass "config validate"
else
  warn "config validate failed (may need config file)"
fi

# Data dir
DATA_DIR="${CORTEX_DATA_DIR:-$HOME/.cortex}"
if [ -d "$DATA_DIR" ]; then
  pass "data directory exists: $DATA_DIR"
else
  warn "data directory not yet created: $DATA_DIR (created on first run)"
fi

# Provider keys (presence only, no values)
echo ""
echo "--- Provider Keys ---"
check_key() {
  local name="$1" var="$2"
  if [ -n "${!var:-}" ]; then
    pass "$name: present"
  else
    warn "$name: not set ($var)"
  fi
}
check_key "Groq" "GROQ_API_KEY"
check_key "Gemini" "GEMINI_API_KEY"
check_key "Cerebras" "CEREBRAS_API_KEY"
check_key "OpenRouter" "OPENROUTER_API_KEY"

# Ollama
echo ""
echo "--- Ollama ---"
if command -v ollama >/dev/null 2>&1; then
  pass "Ollama: $(ollama --version 2>/dev/null || echo 'installed')"
  if curl -s http://localhost:11434/api/tags >/dev/null 2>&1; then
    pass "Ollama server: reachable"
  else
    warn "Ollama server not reachable (start with: ollama serve)"
  fi
else
  warn "Ollama not found (optional, for local LLM)"
fi

# Gates
echo ""
echo "--- Execution Gates ---"
gate() {
  local name="$1" var="$2"
  if [ "${!var:-false}" = "true" ]; then
    pass "$name: enabled"
  else
    warn "$name: disabled (set $var=true to enable)"
  fi
}
gate "Real providers" "CORTEX_ENABLE_REAL_PROVIDERS"
gate "Real execution" "CORTEX_ENABLE_REAL_EXECUTION"
gate "Dashboard exec" "CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION"

echo ""
echo "--- Next Steps ---"
echo "  1. cp .env.example .env and fill in your provider keys"
echo "  2. source .env"
echo "  3. cargo build --release"
echo "  4. ./target/release/cortex dashboard serve"
echo "  5. Open http://127.0.0.1:8787"
echo ""
echo "=== Doctor complete ==="
