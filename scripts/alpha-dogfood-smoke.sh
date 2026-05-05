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
SEED_OUT=$("$CORTEX" alpha seed-demo-data)
echo "$SEED_OUT"
echo "$SEED_OUT" | grep -q "source: synthetic_dev"
echo "$SEED_OUT" | grep -q "not_real_benchmark: true"

echo "--- alpha seed-demo-data (idempotent path) ---"
SEED_AGAIN_OUT=$("$CORTEX" alpha seed-demo-data)
echo "$SEED_AGAIN_OUT"
echo "$SEED_AGAIN_OUT" | grep -q "source: synthetic_dev"
echo "$SEED_AGAIN_OUT" | grep -q "not_real_benchmark: true"

echo "--- alpha report (json) ---"
REPORT=$("$CORTEX" alpha report)
echo "$REPORT" | python3 -c "
import json,sys
d=json.load(sys.stdin)
assert d['execution_mode']=='mock_only', 'wrong mode'
assert d['prompt_execution'] is False, 'prompt_execution must be false'
assert d.get('real_provider_execution') == 'not_implemented', 'real_provider_execution should be not_implemented'
assert d.get('demo_data_seeded') is True, 'demo_data_seeded should be true after seeding'
assert isinstance(d.get('known_limitations'), list) and len(d.get('known_limitations')) >= 1, 'known_limitations missing'
print('report ok')
"

echo "--- alpha report (markdown) ---"
"$CORTEX" alpha report --markdown | grep "# Cortex Alpha Report"

echo "--- alpha clear-demo-data ---"
CLEAR_OUT=$("$CORTEX" alpha clear-demo-data)
echo "$CLEAR_OUT"
echo "$CLEAR_OUT" | grep -q "source_filter: synthetic_dev"

echo "--- alpha report after clear (json) ---"
POST_CLEAR_REPORT=$("$CORTEX" alpha report)
echo "$POST_CLEAR_REPORT" | python3 -c "
import json,sys
d=json.load(sys.stdin)
assert d.get('demo_data_seeded') is False, 'demo_data_seeded should be false after clear'
print('post-clear report ok')
"

echo "--- alpha demo-plan ---"
DEMO_PLAN_OUT=$("$CORTEX" alpha demo-plan)
echo "$DEMO_PLAN_OUT"
echo "$DEMO_PLAN_OUT" | grep -q "execution_mode: mock_only"
echo "$DEMO_PLAN_OUT" | grep -q "prompt_execution: false"

echo "=== alpha-dogfood-smoke: PASS ==="
