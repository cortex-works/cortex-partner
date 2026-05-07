#!/usr/bin/env bash
# Cortex Partner v0.1 Local Alpha — Smoke Test
# Safe to run. No provider calls. No secrets printed.
# Set CORTEX_ENABLE_LOCAL_ALPHA_FULL_SMOKE=true for dashboard server test.

set -euo pipefail

echo "=== local-alpha-smoke ==="

PASS=0
FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }

# 1. Build
echo "--- build ---"
if cargo check --workspace >/dev/null 2>&1; then
  pass "cargo check"
else
  fail "cargo check"
  exit 1
fi

# 2. Config
echo "--- config ---"
if cargo run --bin cortex -- config validate >/dev/null 2>&1; then
  pass "config validate"
else
  fail "config validate"
fi

# 3. Provider list
echo "--- provider free-doctor ---"
if cargo run --bin cortex -- provider free-doctor >/dev/null 2>&1; then
  pass "provider free-doctor"
else
  fail "provider free-doctor"
fi

# 4. Alpha guide
echo "--- alpha guide ---"
if cargo run --bin cortex -- alpha guide >/dev/null 2>&1; then
  pass "alpha guide"
else
  fail "alpha guide"
fi

# 5. Dashboard routes
echo "--- dashboard routes ---"
if cargo run --bin cortex -- dashboard routes >/dev/null 2>&1; then
  pass "dashboard routes"
else
  fail "dashboard routes"
fi

# 6. Exec policy
echo "--- exec policy ---"
if cargo run --bin cortex -- exec policy >/dev/null 2>&1; then
  pass "exec policy"
else
  fail "exec policy"
fi

# 7. Provider health
echo "--- provider health ---"
if cargo run --bin cortex -- provider health >/dev/null 2>&1; then
  pass "provider health"
else
  fail "provider health"
fi

# 8. Web frontend check (if node available)
echo "--- web frontend ---"
if command -v npm >/dev/null 2>&1; then
  if (cd apps/web && npm run check >/dev/null 2>&1); then
    pass "npm run check (web frontend)"
  else
    warn "npm run check failed"
  fi
else
  warn "npm not found, skip web frontend check"
fi

# 9. Optional full smoke with dashboard server
if [ "${CORTEX_ENABLE_LOCAL_ALPHA_FULL_SMOKE:-}" = "true" ]; then
  echo "--- full smoke (dashboard server) ---"
  export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
  cargo build --release --bin cortex >/dev/null 2>&1
  PORT=8787
  cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port "$PORT" &
  PID=$!
  sleep 2
  cleanup() { kill "$PID" 2>/dev/null || true; wait "$PID" 2>/dev/null || true; }
  trap cleanup EXIT
  if curl -sf "http://127.0.0.1:$PORT/api/status" >/dev/null 2>&1; then
    pass "dashboard /api/status"
  else
    fail "dashboard /api/status"
  fi
fi

echo ""
echo "=== local-alpha-smoke: $PASS passed, $FAIL failed ==="
if [ "$FAIL" -gt 0 ]; then exit 1; fi
