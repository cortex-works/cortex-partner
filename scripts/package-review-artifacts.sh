#!/usr/bin/env bash
# Package Review Artifacts
# Creates review artifact zip with screenshots and docs
set -euo pipefail
DIR="$(cd "$(dirname "$0")/.." && pwd)"
SCREENSHOT_DIR="$DIR/artifacts/ui-overview"
PHASE_NAME="${PHASE_NAME:-${CORTEX_REVIEW_ARTIFACT_NAME:-phase1.63}}"
ZIPNAME="cortex-partner-${PHASE_NAME}-review-artifacts.zip"

if [ ! -d "$SCREENSHOT_DIR" ]; then
  echo "ERROR: No screenshots found at $SCREENSHOT_DIR"
  echo "Run: CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh"
  exit 1
fi

PNG_COUNT=$(find "$SCREENSHOT_DIR" -maxdepth 1 -name "*.png" -size +0c | wc -l | tr -d ' ')
if [ "$PNG_COUNT" -lt 7 ]; then
  echo "ERROR: Only $PNG_COUNT screenshots found (need 7)"
  exit 1
fi

echo "Packaging $PNG_COUNT screenshots from $SCREENSHOT_DIR"

cd "$DIR"
rm -f "$ZIPNAME"

zip -r "$ZIPNAME" artifacts/ui-overview/*.png >/dev/null 2>&1

for doc in "docs/${PHASE_NAME}-no-push-release-closure.md" docs/release-readiness-report.md docs/manual-dogfood-guide.md; do
  [ -f "$doc" ] && zip "$ZIPNAME" "$doc" >/dev/null 2>&1 && echo "  added $doc" || true
done

# Verify zip is clean
if unzip -l "$ZIPNAME" 2>/dev/null | grep -qiE "\.env$|id_rsa|\.pem$|\.key$|node_modules/|target/|dist/"; then
  echo "ERROR: review artifact contains excluded files"
  exit 1
fi

SIZE=$(ls -lh "$ZIPNAME" | awk '{print $5}')
echo "Review artifact created: $(pwd)/$ZIPNAME ($SIZE)"
