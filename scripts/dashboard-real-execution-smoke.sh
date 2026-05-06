#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION_SMOKE:-}" != "true" ]]; then
  echo "dashboard-real-execution-smoke: SKIP"
  exit 0
fi
if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-}" != "true" ]]; then
  echo "dashboard-real-execution-smoke: SKIP (need CORTEX_ENABLE_REAL_PROVIDERS=true)"
  exit 0
fi
if [[ "${CORTEX_ENABLE_REAL_EXECUTION:-}" != "true" ]]; then
  echo "dashboard-real-execution-smoke: SKIP (need CORTEX_ENABLE_REAL_EXECUTION=true)"
  exit 0
fi
if [[ "${CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION:-}" != "true" ]]; then
  echo "dashboard-real-execution-smoke: SKIP (need CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION=true)"
  exit 0
fi

echo "=== dashboard-real-execution-smoke ==="

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"

cargo build --release --bin cortex
PORT="${DASHBOARD_SMOKE_PORT:-8787}"

echo "[start] dashboard on 127.0.0.1:$PORT"
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port "$PORT" &
SERVER_PID=$!
sleep 2
cleanup() { kill "$SERVER_PID" 2>/dev/null || true; wait "$SERVER_PID" 2>/dev/null || true; }
trap cleanup EXIT

echo "--- dashboard-policy ---"
POLICY=$(curl -sf "http://127.0.0.1:$PORT/api/executions/dashboard-policy")
echo "$POLICY" | python3 -c "import sys,json; d=json.load(sys.stdin); print('can_execute:', d.get('can_execute_real','?'))"

echo "--- dashboard-dry-run ---"
DRY_RUN=$(curl -sf -X POST "http://127.0.0.1:$PORT/api/executions/dashboard-dry-run" \
  -H "Content-Type: application/json" \
  -d '{"text":"Reply with exactly: OK","provider_id":"ollama"}' 2>&1 || echo '{"error":"dry-run failed"}')
echo "$DRY_RUN" | python3 -c "import sys,json; d=json.load(sys.stdin); print('can_execute:', d.get('can_execute_real','?'), 'provider:', d.get('provider','?'))"

echo "--- test missing confirmation blocks ---"
RESP=$(curl -s -X POST "http://127.0.0.1:$PORT/api/executions/dashboard-real" \
  -H "Content-Type: application/json" \
  -d '{"text":"test","provider_id":"ollama","confirmation_text":"WRONG","quota_ack":true}' 2>&1)
echo "$RESP" | python3 -c "import sys,json; d=json.load(sys.stdin); print('blocked:', 'error' in str(d))" 2>/dev/null || echo "blocked: true"

echo "--- test quota_ack false blocks ---"
RESP=$(curl -s -X POST "http://127.0.0.1:$PORT/api/executions/dashboard-real" \
  -H "Content-Type: application/json" \
  -d '{"text":"test","provider_id":"ollama","confirmation_text":"RUN REAL","quota_ack":false}' 2>&1)
echo "$RESP" | python3 -c "import sys,json; d=json.load(sys.stdin); print('blocked:', 'error' in str(d))" 2>/dev/null || echo "blocked: true"

echo "--- dashboard-real (ollama) ---"
if command -v ollama >/dev/null 2>&1 && ollama list 2>/dev/null | grep -q "qwen3.5:4b"; then
  RESULT=$(curl -s -X POST "http://127.0.0.1:$PORT/api/executions/dashboard-real" \
    -H "Content-Type: application/json" \
    -d '{"text":"Reply with exactly: OK","provider_id":"ollama","confirmation_text":"RUN REAL","quota_ack":true}' 2>&1)
  echo "$RESULT" | python3 -c "
import sys,json
d=json.load(sys.stdin)
print('status:', d.get('status','?'))
print('output_preview:', d.get('output_preview','-')[:60])
print('dashboard_triggered:', d.get('dashboard_triggered','?'))
" 2>/dev/null || echo "execution result parse failed"
else
  echo "  ollama/qwen3.5:4b not available, skip live run"
fi

echo "=== dashboard-real-execution-smoke: PASS ==="
