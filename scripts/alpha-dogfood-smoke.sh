#!/usr/bin/env bash
set -euo pipefail

# Alpha dogfood smoke test
# Skips unless CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true is set

if [[ "${CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE:-false}" != "true" ]]; then
  echo "alpha-dogfood-smoke: SKIP (set CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true to run)"
  exit 0
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
CORTEX="${CORTEX_BIN:-$REPO_ROOT/target/debug/cortex}"
DB_DIR=$(mktemp -d)
export CORTEX_DATA_DIR="$DB_DIR"
trap 'rm -rf "$DB_DIR"' EXIT

if [[ ! -x "$CORTEX" ]]; then
  echo "alpha-dogfood-smoke: FAIL (binary not found: $CORTEX)"
  echo "hint: run 'cargo build --bin cortex' or set CORTEX_BIN"
  exit 1
fi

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
if echo "$REPORT" | grep -q "SECRET_SHOULD_NOT_APPEAR"; then
  echo "alpha-dogfood-smoke: FAIL (secret sentinel leaked in alpha report json)"
  exit 1
fi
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
REPORT_MD=$("$CORTEX" alpha report --markdown)
echo "$REPORT_MD" | grep "# Cortex Alpha Report"
if echo "$REPORT_MD" | grep -q "Execute Real"; then
  echo "alpha-dogfood-smoke: FAIL (markdown report implies real execution)"
  exit 1
fi
if echo "$REPORT_MD" | grep -q "SECRET_SHOULD_NOT_APPEAR"; then
  echo "alpha-dogfood-smoke: FAIL (secret sentinel leaked in alpha report markdown)"
  exit 1
fi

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
if echo "$DEMO_PLAN_OUT" | grep -q "Execute Real"; then
  echo "alpha-dogfood-smoke: FAIL (demo plan references Execute Real)"
  exit 1
fi

echo "=== alpha-dogfood-smoke: PASS ==="
echo "alpha-dogfood-smoke summary: mock-only checks, synthetic data checks, and leak checks passed"
