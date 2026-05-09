#!/usr/bin/env bash
# Cortex Partner v0.1 Local Alpha — Release Check
# Safe to run. No live provider calls. No secrets printed.

set -euo pipefail

PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
warn() { echo "  WARN: $1"; }

echo "=== v0.1 Local Alpha Release Check ==="
echo ""

# 1. Format
echo "--- cargo fmt ---"
if cargo fmt --all -- --check >/dev/null 2>&1; then
  pass "cargo fmt"
else
  fail "cargo fmt"
fi

# 2. Clippy
echo "--- cargo clippy ---"
if cargo clippy --all-targets --all-features -- -D warnings >/dev/null 2>&1; then
  pass "cargo clippy"
else
  fail "cargo clippy"
fi

# 3. Tests
echo "--- cargo test ---"
if cargo test --all >/dev/null 2>&1; then
  pass "cargo test --all"
else
  fail "cargo test --all"
fi

# 4. Web frontend
echo "--- web frontend ---"
if command -v npm >/dev/null 2>&1; then
  if (cd apps/web && npm run check >/dev/null 2>&1); then
    pass "npm run check"
  else
    fail "npm run check"
  fi
else
  warn "npm not found, skipping web check"
fi

# 5. Config
echo "--- config validate ---"
if cargo run --bin cortex -- config validate >/dev/null 2>&1; then
  pass "config validate"
else
  fail "config validate"
fi

# 6. CLI smokes
echo "--- local smokes ---"
for smoke in cli-smoke mcp-smoke local-alpha-smoke; do
  if ./scripts/${smoke}.sh >/dev/null 2>&1; then
    pass "${smoke}.sh"
  else
    fail "${smoke}.sh"
  fi
done

# 7. .env safety
echo "--- .env safety ---"
if git ls-files .env | grep -q .; then
  fail ".env is tracked by git — remove from tracking"
else
  pass ".env not tracked"
fi

# 8. Archive cleanliness check
echo "--- archive check ---"
ARCHIVE="cortex-partner-v0.1.0-alpha.2-check.zip"
git archive --format=zip --output "$ARCHIVE" HEAD >/dev/null 2>&1
if unzip -l "$ARCHIVE" 2>/dev/null | grep -qE "__MACOSX|\.DS_Store|target/|node_modules/|dist/|Archive\.zip|test-results|\.env$|id_rsa|\.pem"; then
  fail "archive contains excluded files"
else
  pass "archive clean"
fi
rm -f "$ARCHIVE"

# 9. Docs files
echo "--- docs ---"
for doc in README.md CHANGELOG.md RELEASE_NOTES.md docs/install.md docs/configuration.md docs/local-alpha-scope.md docs/troubleshooting.md; do
  if [ -f "$doc" ]; then
    pass "exists: $doc"
  else
    fail "missing: $doc"
  fi
done

echo ""
echo "=== v0.1 Release Check: $PASS passed, $FAIL failed ==="
if [ "$FAIL" -gt 0 ]; then
  echo "Fix failures before release."
  exit 1
fi
echo "Ready for v0.1 local alpha release."
