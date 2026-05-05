#!/usr/bin/env bash
set -euo pipefail

# Alpha dogfood smoke test
# Skips unless CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true is set

if [[ "${CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE:-false}" != "true" ]]; then
  echo "alpha-dogfood-smoke: SKIP (set CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true to run)"
  exit 0
fi

CORTEX="${CORTEX_BIN:-./target/debug/cortex}"
DB_DIR=$(mktemp -d)
export CORTEX_DATA_DIR="$DB_DIR"
trap 'rm -rf "$DB_DIR"' EXIT

echo "=== alpha-dogfood-smoke ==="
echo "Using db dir: $DB_DIR"
echo "Using binary: $CORTEX"

echo "--- alpha status ---"
"$CORTEX" alpha status

echo "--- alpha doctor ---"
"$CORTEX" alpha doctor

echo "--- alpha seed-demo-data ---"
"$CORTEX" alpha seed-demo-data

echo "--- alpha report (json) ---"
REPORT=$("$CORTEX" alpha report)
echo "$REPORT" | python3 -c "import json,sys; d=json.load(sys.stdin); assert d['execution_mode']=='mock_only', 'wrong mode'; assert d['prompt_execution']==False, 'prompt_execution must be false'; print('report ok')"

echo "--- alpha report (markdown) ---"
"$CORTEX" alpha report --markdown | grep "# Cortex Alpha Report"

echo "--- alpha clear-demo-data ---"
"$CORTEX" alpha clear-demo-data

echo "--- alpha demo-plan ---"
"$CORTEX" alpha demo-plan

echo "=== alpha-dogfood-smoke: PASS ==="
