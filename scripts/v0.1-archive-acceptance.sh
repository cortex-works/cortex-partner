#!/usr/bin/env bash
# v0.1 Release Archive Acceptance Tests

set -euo pipefail

PASS=0; FAIL=0
pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }

echo "=== v0.1 Archive Acceptance ==="

ARCHIVE="$(mktemp -d)/v0.1-check.zip"
git archive --format=zip --output "$ARCHIVE" HEAD 2>/dev/null
echo "[archive: $ARCHIVE]"

list_files() {
  unzip -l "$ARCHIVE" 2>/dev/null | awk 'NR>3 && NF>3 {print $NF}' | grep -v "^----" | grep -v "^$"
}

FILES=$(list_files)

# D1: .env excluded
echo "--- D1: .env excluded ---"
if echo "$FILES" | grep -q "^\.env$"; then
  fail ".env in archive"
else
  pass ".env not in archive"
fi

# D2: Build junk excluded
echo "--- D2: build junk excluded ---"
if echo "$FILES" | grep -qE "^(target/|node_modules/|dist/)"; then
  fail "build junk in archive"
else
  pass "no build junk"
fi

# D3: macOS junk excluded
echo "--- D3: macOS junk excluded ---"
if echo "$FILES" | grep -qE "__MACOSX|\.DS_Store"; then
  fail "macOS junk in archive"
else
  pass "no macOS junk"
fi

# D4: No private keys
echo "--- D4: no private keys ---"
if echo "$FILES" | grep -qE "id_rsa|\.pem$|\.key$"; then
  fail "private key in archive"
else
  pass "no private keys"
fi

# D5-D8: Required files present
echo "--- required files ---"
for f in README.md RELEASE_NOTES.md CHANGELOG.md .env.example \
  docs/install.md docs/configuration.md docs/local-alpha-scope.md docs/troubleshooting.md \
  scripts/v0.1-release-check.sh scripts/local-alpha-smoke.sh scripts/local-alpha-doctor.sh; do
  if echo "$FILES" | grep -q "$f"; then
    pass "exists: $f"
  else
    fail "missing: $f"
  fi
done

rm -f "$ARCHIVE"

echo ""
echo "=== Archive Acceptance: $PASS passed, $FAIL failed ==="
[ "$FAIL" -eq 0 ] || exit 1
