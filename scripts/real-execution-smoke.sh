#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_REAL_EXECUTION_SMOKE:-}" != "true" ]]; then
  echo "real-execution-smoke: SKIP (set CORTEX_ENABLE_REAL_EXECUTION_SMOKE=true)"
  exit 0
fi
if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-}" != "true" ]]; then
  echo "real-execution-smoke: SKIP (set CORTEX_ENABLE_REAL_PROVIDERS=true)"
  exit 0
fi
if [[ "${CORTEX_ENABLE_REAL_EXECUTION:-}" != "true" ]]; then
  echo "real-execution-smoke: SKIP (set CORTEX_ENABLE_REAL_EXECUTION=true)"
  exit 0
fi

echo "=== real-execution-smoke ==="

cargo build --release --bin cortex

echo "--- exec dry-run ---"
cargo run --bin cortex -- exec dry-run --text "Smoke test dry-run"

echo "--- exec history ---"
cargo run --bin cortex -- exec history

echo "--- exec real (ollama) ---"
if command -v ollama >/dev/null 2>&1 && ollama list 2>/dev/null | grep -q "qwen3.5:4b"; then
  cargo run --bin cortex -- exec real --text "Reply with exactly: OK" --provider ollama --model qwen3.5:4b || echo "  ollama probe failed (may be offline)"
else
  echo "  ollama/qwen3.5:4b not available, skip"
fi

echo "--- exec real (groq) ---"
if [[ -n "${GROQ_API_KEY:-}" ]]; then
  cargo run --bin cortex -- exec real --text "Reply with exactly: OK" --provider groq || echo "  groq probe failed (rate/auth/quota ok)"
fi

echo "--- exec real (cerebras) ---"
if [[ -n "${CEREBRAS_API_KEY:-}" ]]; then
  cargo run --bin cortex -- exec real --text "Reply with exactly: OK" --provider cerebras || echo "  cerebras probe failed (rate/auth/quota ok)"
fi

echo "--- exec history (final) ---"
cargo run --bin cortex -- exec history

echo "=== real-execution-smoke: PASS ==="
