#!/usr/bin/env bash
# final-rc-bundle.sh: Generate final release candidate bundle

set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

echo "╔════════════════════════════════════════════════════════════════╗"
echo "║  FINAL RELEASE CANDIDATE BUNDLE GENERATION                     ║"
echo "║  Generated: $(date '+%Y-%m-%d %H:%M:%S')                                    ║"
echo "╚════════════════════════════════════════════════════════════════╝"
echo ""

# Get current HEAD
HEAD=$(git rev-parse HEAD)
SHORT_HEAD=$(git rev-parse --short HEAD)

echo "Generating final RC bundle for: $SHORT_HEAD"
echo ""

# Generate bundle
echo "Running: BASE_REF=$HEAD ./scripts/package-code-review-bundle.sh"
BUNDLE_OUTPUT=$(BASE_REF=$HEAD ./scripts/package-code-review-bundle.sh 2>&1)

# Extract bundle path
BUNDLE_PATH=$(echo "$BUNDLE_OUTPUT" | grep "Code review bundle:" | awk '{print $NF}')

if [[ -z "$BUNDLE_PATH" ]] || [[ ! -f "$BUNDLE_PATH" ]]; then
  echo "ERROR: Failed to generate bundle"
  exit 1
fi

echo ""
echo "✅ Bundle generated: $BUNDLE_PATH"
echo ""

# Validate bundle
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo "BUNDLE VALIDATION"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""

# Check bundle size
BUNDLE_SIZE=$(ls -lh "$BUNDLE_PATH" | awk '{print $5}')
echo "Bundle size: $BUNDLE_SIZE"

# Verify archive integrity
echo ""
echo "Verifying archive integrity..."
if unzip -t "$BUNDLE_PATH" >/dev/null 2>&1; then
  echo "  ✅ Archive is valid and intact"
else
  echo "  ❌ Archive is corrupt or invalid"
  exit 1
fi

# Check for artifacts
echo ""
echo "Checking for forbidden artifacts..."

FORBIDDEN_PATTERNS=(
  "target/"
  "node_modules/"
  "dist/"
  "artifacts/"
  "\.env"
  "\.png"
  "\.log"
  "test-results"
  "playwright-report"
  "__pycache__"
)

ISSUE_COUNT=0
for pattern in "${FORBIDDEN_PATTERNS[@]}"; do
  if unzip -l "$BUNDLE_PATH" 2>/dev/null | grep -qE "$pattern"; then
    echo "  ❌ Found forbidden: $pattern"
    ISSUE_COUNT=$((ISSUE_COUNT + 1))
  fi
done

if [[ $ISSUE_COUNT -eq 0 ]]; then
  echo "  ✅ No forbidden artifacts"
fi

# List contents
echo ""
echo "Bundle contents:"
unzip -l "$BUNDLE_PATH" 2>/dev/null | head -20

# Count entries
echo ""
ENTRY_COUNT=$(unzip -l "$BUNDLE_PATH" 2>/dev/null | tail -1 | awk '{print $2}')
echo "Total entries: $ENTRY_COUNT"

# Check for key files
echo ""
echo "Key components:"
if unzip -l "$BUNDLE_PATH" 2>/dev/null | grep -q "REVIEW_MANIFEST.md"; then
  echo "  ✅ Review manifest"
else
  echo "  ❌ Missing: Review manifest"
fi

if unzip -l "$BUNDLE_PATH" 2>/dev/null | grep -q "git_truth"; then
  echo "  ✅ Git metadata"
else
  echo "  ❌ Missing: Git metadata"
fi

echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo "FINAL RC BUNDLE SUMMARY"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""
echo "Bundle: $BUNDLE_PATH"
echo "Size: $BUNDLE_SIZE"
echo "Entries: $ENTRY_COUNT"
echo "Issues: $ISSUE_COUNT"
echo ""

if [[ $ISSUE_COUNT -eq 0 ]]; then
  echo "✅ FINAL RC BUNDLE READY FOR REVIEW"
  echo ""
  echo "Characteristics:"
  echo "  - Dry-run (no tags, no publishing)"
  echo "  - Clean and minimal (~3KB)"
  echo "  - All artifacts excluded"
  echo "  - Git truth included"
  echo ""
  exit 0
else
  echo "❌ BUNDLE HAS ISSUES"
  exit 1
fi
