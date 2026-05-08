#!/usr/bin/env bash
# Dynamic Tools Smoke Test
# Safe. No provider calls. No secrets.

set -euo pipefail
PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }

echo "=== Dynamic Tools Smoke ==="
export CORTEX_DATA_DIR="${CORTEX_DATA_DIR:-$(mktemp -d)}"
BIN="cargo run --bin cortex --"
echo "[temp dir: $CORTEX_DATA_DIR]"

# Init DB
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 9880 >/dev/null 2>&1 &
P=$!; sleep 2; kill $P 2>/dev/null || true; wait $P 2>/dev/null || true

# 1. Catalog
echo "--- tools catalog ---"
if $BIN tools catalog >/dev/null 2>&1; then pass "tools catalog"; else fail "tools catalog"; fi

# 2. Dynamic policy
echo "--- dynamic policy ---"
if $BIN tools dynamic-policy >/dev/null 2>&1; then pass "dynamic policy"; else fail "dynamic policy"; fi

# 3. Execute git status
echo "--- git.status ---"
R=$($BIN tools dynamic-run project.git.status --json-args '{}' 2>/dev/null)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert d['status']=='ok'" 2>/dev/null; then pass "git.status"; else fail "git.status"; fi

# 4. Read README
echo "--- read README ---"
R=$($BIN tools dynamic-run project.files.read --json-args '{"path":"README.md"}' 2>/dev/null)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert d['status']=='ok'" 2>/dev/null; then pass "read README"; else fail "read README"; fi

# 5. Deny .env
echo "--- deny .env ---"
R=$($BIN tools dynamic-run project.files.read --json-args '{"path":".env"}' 2>/dev/null)
if echo "$R" | python3 -c "import sys,json; d=json.load(sys.stdin); assert d['status']=='denied'" 2>/dev/null; then pass "deny .env"; else fail "deny .env"; fi

# 6. Audit
echo "--- audit ---"
if $BIN tools dynamic-audit >/dev/null 2>&1; then pass "dynamic audit"; else fail "dynamic audit"; fi

# 7. Native schema
echo "--- native schema ---"
if $BIN tools native-schema --provider groq 2>/dev/null | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then pass "native schema"; else fail "native schema"; fi

# 8. Token benchmark with tools
echo "--- benchmark --use-tools ---"
if $BIN partner benchmark-tokens --scenario repo_summary --use-tools >/dev/null 2>&1; then pass "benchmark --use-tools"; else fail "benchmark --use-tools"; fi

# 9. Token report
echo "--- token report ---"
if $BIN partner token-report --json 2>/dev/null | python3 -c "import sys,json; json.load(sys.stdin)" 2>/dev/null; then pass "token report --json"; else fail "token report --json"; fi

# 10. Security
echo "--- security ---"
ALL=$($BIN tools dynamic-audit --json 2>/dev/null)
if echo "$ALL" | grep -qiE "SECRET|sk-[a-zA-Z0-9]{20,}"; then fail "secret in audit"; else pass "no secrets"; fi

echo ""
echo "=== Dynamic Tools Smoke: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
