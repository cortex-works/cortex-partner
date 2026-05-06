#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_REAL_EXECUTION_RELIABILITY_SMOKE:-}" != "true" ]]; then
  echo "real-execution-reliability-smoke: SKIP"
  exit 0
fi

echo "=== real-execution-reliability-smoke ==="

cargo build --release --bin cortex

echo "--- exec policy ---"
cargo run --bin cortex -- exec policy

echo "--- exec budget ---"
cargo run --bin cortex -- exec budget

echo "--- exec report --json (parse test) ---"
cargo run --bin cortex -- exec report --json 2>&1 | head -5

echo "--- exec reliability ---"
cargo run --bin cortex -- exec reliability

echo "--- provider health ---"
cargo run --bin cortex -- provider health

echo "--- check kill switch ---"
if CORTEX_ENABLE_REAL_PROVIDERS=true CORTEX_ENABLE_REAL_EXECUTION=true CORTEX_REAL_EXECUTION_KILL_SWITCH=true cargo run --bin cortex -- exec real --text "test" --provider ollama --model qwen3.5:4b 2>&1 | grep -q "kill switch"; then
  echo "PASS: kill switch blocks"
else
  echo "FAIL: kill switch did not block"
  exit 1
fi

echo "=== real-execution-reliability-smoke: PASS ==="

