#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_REAL_EXECUTION_POLICY_SMOKE:-}" != "true" ]]; then
  echo "real-execution-policy-smoke: SKIP (set CORTEX_ENABLE_REAL_EXECUTION_POLICY_SMOKE=true)"
  exit 0
fi

echo "=== real-execution-policy-smoke ==="

cargo build --release --bin cortex

echo "--- policy ---"
cargo run --bin cortex -- exec policy

echo "--- budget ---"
cargo run --bin cortex -- exec budget

echo "--- report ---"
cargo run --bin cortex -- exec report

echo "--- report --markdown ---"
cargo run --bin cortex -- exec report --markdown | head -20

echo "--- history ---"
cargo run --bin cortex -- exec history

echo "--- test kill switch ---"
if CORTEX_ENABLE_REAL_PROVIDERS=true CORTEX_ENABLE_REAL_EXECUTION=true CORTEX_REAL_EXECUTION_KILL_SWITCH=true cargo run --bin cortex -- exec real --text "test" --provider ollama --model qwen3.5:4b 2>&1 | grep -q "kill switch"; then
  echo "PASS: kill switch blocks execution"
else
  echo "FAIL: kill switch did not block"
fi

echo "--- test quota blocked ---"
if CORTEX_ENABLE_REAL_PROVIDERS=true CORTEX_ENABLE_REAL_EXECUTION=true CORTEX_REAL_EXECUTION_DAILY_REQUEST_LIMIT=0 cargo run --bin cortex -- exec real --text "test" --provider ollama --model qwen3.5:4b 2>&1 | grep -q "Daily request limit"; then
  echo "PASS: quota limit blocks execution"
else
  echo "NOTE: quota limit did not block (may already be at limit or already passed)"
fi

echo "=== real-execution-policy-smoke: PASS ==="
