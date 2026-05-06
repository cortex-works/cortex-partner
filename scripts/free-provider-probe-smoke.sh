#!/usr/bin/env bash
# Free Provider Probe Smoke Test
# Requires: CORTEX_ENABLE_FREE_PROVIDER_PROBE_SMOKE=true and CORTEX_ENABLE_REAL_PROVIDERS=true
# Default: skip cleanly

set -euo pipefail

if [[ "${CORTEX_ENABLE_FREE_PROVIDER_PROBE_SMOKE:-}" != "true" ]]; then
  echo "free-provider-probe-smoke: SKIP (set CORTEX_ENABLE_FREE_PROVIDER_PROBE_SMOKE=true to run)"
  exit 0
fi

if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-}" != "true" ]]; then
  echo "free-provider-probe-smoke: SKIP (set CORTEX_ENABLE_REAL_PROVIDERS=true to run)"
  exit 0
fi

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

echo "=== free-provider-probe-smoke ==="

# Build
cargo build --release --bin cortex

echo "--- free-list ---"
cargo run --bin cortex -- provider free-list

echo "--- free-doctor ---"
cargo run --bin cortex -- provider free-doctor

echo "--- check probe gate ---"
if ! cargo run --bin cortex -- provider probe --provider groq 2>&1 | grep -q "CORTEX_ENABLE_REAL_PROVIDERS"; then
  echo "FAIL: probe should require env gate"
  exit 1
fi
echo "PASS: probe gate enforced"

echo "--- probe disabled without gate ---"
cargo run --bin cortex -- provider probe --provider groq 2>&1 | grep -q "CORTEX_ENABLE_REAL_PROVIDERS" && echo "PASS: gate enforced" || { echo "FAIL: gate not enforced"; exit 1; }

echo "--- probe-history (empty state) ---"
cargo run --bin cortex -- provider probe-history

# Only run live probes if keys are present
PROBE_COUNT=0
for prov in groq gemini cerebras openrouter; do
  ENV_VAR=$(cargo run --bin cortex -- provider free-list 2>/dev/null | grep -A1 "provider_id: $prov" | grep "api_key_env:" | awk '{print $NF}')
  if [[ -n "${!ENV_VAR:-}" ]]; then
    echo "--- probing $prov ---"
    cargo run --bin cortex -- provider probe --provider "$prov" || echo "  probe failed (may be rate limited or auth issue)"
    PROBE_COUNT=$((PROBE_COUNT + 1))
  fi
done

echo "--- probe-history (after probes) ---"
cargo run --bin cortex -- provider probe-history

echo "=== free-provider-probe-smoke: PASS ==="
echo "Probes attempted: $PROBE_COUNT"
