#!/usr/bin/env bash
# Package Review Artifacts
# Creates review artifact zip with screenshots and docs
set -euo pipefail

if [[ "${CORTEX_RELEASE_MODE:-false}" != "true" && "${CORTEX_FINAL_RELEASE_STRICT:-false}" != "true" ]]; then
    echo "This is a release-mode script. For normal review use scripts/package-code-review-bundle.sh" >&2
    echo "Set CORTEX_RELEASE_MODE=true to package screenshot and phase-log review artifacts." >&2
    exit 1
fi

if [[ "${CORTEX_RELEASE_ARTIFACTS_APPROVED:-false}" != "true" ]]; then
    echo "ERROR: CORTEX_RELEASE_ARTIFACTS_APPROVED is not set to true." >&2
    echo "Release artifact generation cannot run without explicit approval." >&2
    echo "Set CORTEX_RELEASE_ARTIFACTS_APPROVED=true to proceed." >&2
    exit 1
fi

DIR="$(cd "$(dirname "$0")/.." && pwd)"
SCREENSHOT_DIR="$DIR/artifacts/ui-overview"
MANIFEST_PATH="$SCREENSHOT_DIR/screenshot-manifest.json"
LOG_DIR="$DIR/artifacts/logs"
PHASE_NAME="${PHASE_NAME:-${CORTEX_REVIEW_ARTIFACT_NAME:-phase1.70}}"
ZIPNAME="cortex-partner-${PHASE_NAME}-review-artifacts.zip"
CURRENT_SHA="$(git -C "$DIR" rev-parse HEAD)"

case "$PHASE_NAME" in
    phase1.67) PHASE_DOC="docs/phase1.67-artifact-correction.md" ;;
    phase1.68) PHASE_DOC="docs/phase1.68-live-workflow-dogfood.md" ;;
    phase1.69) PHASE_DOC="docs/phase1.69-live-provider-rc.md" ;;
    phase1.70) PHASE_DOC="docs/phase1.70-live-provider-bugfix-closure.md" ;;
    *) PHASE_DOC="" ;;
esac

EXPECTED_LOGS=()
case "$PHASE_NAME" in
    phase1.70)
        EXPECTED_LOGS=(
            "artifacts/logs/${PHASE_NAME}-safe-dogfood.log"
            "artifacts/logs/${PHASE_NAME}-safe-dogfood.json"
            "artifacts/logs/${PHASE_NAME}-partner-workflow-dogfood.json"
            "artifacts/logs/${PHASE_NAME}-provider-loop-matrix.json"
            "artifacts/logs/${PHASE_NAME}-live-provider-dogfood.json"
            "artifacts/logs/${PHASE_NAME}-live-partner-workflow-dogfood.json"
            "artifacts/logs/${PHASE_NAME}-native-loop-live-proof.json"
        )
        ;;
esac

ARTIFACT_DOCS=(
    docs/model-parity.md
    docs/provider-model-selection.md
    docs/auto-hybrid-modes.md
        docs/provider-live-parity.md
        docs/native-tool-loop-parity.md
    docs/release-candidate-report.md
    docs/release-readiness-report.md
    docs/manual-dogfood-guide.md
    docs/partner-token-optimization.md
)

if [ -n "$PHASE_DOC" ]; then
    ARTIFACT_DOCS=("$PHASE_DOC" "${ARTIFACT_DOCS[@]}")
fi

if [ ! -d "$SCREENSHOT_DIR" ]; then
  echo "ERROR: No screenshots found at $SCREENSHOT_DIR"
  echo "Run: CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh"
  exit 1
fi

if [ ! -f "$MANIFEST_PATH" ]; then
  echo "ERROR: Missing screenshot manifest at $MANIFEST_PATH"
  exit 1
fi

if [ -n "$PHASE_DOC" ] && [ ! -f "$DIR/$PHASE_DOC" ]; then
    echo "ERROR: Missing phase artifact note at $DIR/$PHASE_DOC"
    exit 1
fi

SAFE_JSON_PATH="$DIR/artifacts/logs/${PHASE_NAME}-safe-dogfood.json"
if [ ! -f "$SAFE_JSON_PATH" ]; then
    echo "ERROR: Missing phase safe dogfood summary at $SAFE_JSON_PATH"
    exit 1
fi
python3 - "$SAFE_JSON_PATH" "$CURRENT_SHA" "$PHASE_NAME" <<'PY'
import json
import pathlib
import sys

path = pathlib.Path(sys.argv[1])
current_sha = sys.argv[2]
phase_name = sys.argv[3]
payload = json.loads(path.read_text())
if payload.get("head_sha") != current_sha:
        raise SystemExit(f"safe dogfood summary head_sha mismatch: {payload.get('head_sha')} != {current_sha}")
required = [
        "live_provider_dogfood",
        "live_partner_workflow_dogfood",
        "provider_loop_matrix_proof",
    "native_loop_live_proof",
        "token_optimization_proof",
]
if phase_name == "phase1.70":
    required.extend([
        "live_provider_json",
        "live_partner_workflow_json",
        "native_loop_live_json",
    ])
missing = [key for key in required if key not in payload]
if missing:
        raise SystemExit(f"safe dogfood summary missing fields: {', '.join(missing)}")
print("safe dogfood summary validation passed")
PY

echo "Validating screenshot manifest: $MANIFEST_PATH"
python3 - "$DIR" "$MANIFEST_PATH" "$CURRENT_SHA" "${CORTEX_PROOF_RUN_STARTED_AT:-}" <<'PY'
import datetime as dt
import hashlib
import json
import pathlib
import sys

repo_root = pathlib.Path(sys.argv[1])
manifest_path = pathlib.Path(sys.argv[2])
current_sha = sys.argv[3]
proof_started_at = sys.argv[4]
manifest = json.loads(manifest_path.read_text())

generated_at = manifest.get("generated_at")
if not isinstance(generated_at, str):
    raise SystemExit("manifest missing generated_at")
generated_dt = dt.datetime.fromisoformat(generated_at.replace("Z", "+00:00"))

if proof_started_at:
    proof_dt = dt.datetime.fromisoformat(proof_started_at.replace("Z", "+00:00"))
    if generated_dt < proof_dt:
        raise SystemExit(
            f"manifest is stale: generated_at={generated_at} proof_started_at={proof_started_at}"
        )

if manifest.get("git_sha") != current_sha:
    raise SystemExit(
        f"manifest git_sha mismatch: {manifest.get('git_sha')} != {current_sha}"
    )

shots = manifest.get("screenshots")
if not isinstance(shots, list) or len(shots) != 7:
    raise SystemExit(f"expected 7 screenshots in manifest, found {len(shots) if isinstance(shots, list) else 'invalid'}")

seen = set()
for shot in shots:
    rel_path = shot.get("path")
    if not isinstance(rel_path, str):
        raise SystemExit("manifest screenshot missing path")
    path = repo_root / rel_path
    if not path.is_file():
        raise SystemExit(f"missing screenshot file: {path}")
    size = path.stat().st_size
    if size <= 0:
        raise SystemExit(f"empty screenshot file: {path}")
    if shot.get("size_bytes") != size:
        raise SystemExit(f"size mismatch for {path}: manifest={shot.get('size_bytes')} actual={size}")
    actual_sha = hashlib.sha256(path.read_bytes()).hexdigest()
    if shot.get("sha256") != actual_sha:
        raise SystemExit(f"sha256 mismatch for {path}")
    if actual_sha in seen:
        raise SystemExit(f"duplicate screenshot sha256 detected: {actual_sha}")
    seen.add(actual_sha)

print("manifest freshness and checksum validation passed")
PY

echo "Packaging screenshots and docs from $SCREENSHOT_DIR"

cd "$DIR"
rm -f "$ZIPNAME"

zip -q "$ZIPNAME" artifacts/ui-overview/*.png artifacts/ui-overview/screenshot-manifest.json

FOUND_DOCS=()
for doc in "${ARTIFACT_DOCS[@]}"; do
  if [ -f "$doc" ]; then
    zip -q "$ZIPNAME" "$doc"
        FOUND_DOCS+=("$doc")
    echo "  added $doc"
  fi
done

shopt -s nullglob
FOUND_LOGS=()
if [ ${#EXPECTED_LOGS[@]} -gt 0 ]; then
    for log in "${EXPECTED_LOGS[@]}"; do
        if [ ! -f "$log" ]; then
            echo "ERROR: Missing expected phase log $log"
            exit 1
        fi
        zip -q "$ZIPNAME" "$log"
        FOUND_LOGS+=("$log")
        echo "  added $log"
    done
else
    for log in artifacts/logs/${PHASE_NAME}-*; do
        if [ -f "$log" ]; then
            zip -q "$ZIPNAME" "$log"
            FOUND_LOGS+=("$log")
            echo "  added $log"
        fi
    done
fi
shopt -u nullglob

if [ ${#FOUND_LOGS[@]} -eq 0 ]; then
    echo "ERROR: No phase-specific logs found for $PHASE_NAME under $LOG_DIR"
    exit 1
fi

SECRET_SCAN_INPUTS=(artifacts/ui-overview/screenshot-manifest.json)
SECRET_SCAN_INPUTS+=("${FOUND_DOCS[@]}")
SECRET_SCAN_INPUTS+=("${FOUND_LOGS[@]}")

SECRET_SCAN_REGEX='(s''k-[A-Za-z0-9]{20,}|AI''za[0-9A-Za-z_-]{20,}|g''sk_[A-Za-z0-9]{20,}|c''sk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,})'

if rg -n "$SECRET_SCAN_REGEX" "${SECRET_SCAN_INPUTS[@]}" 2>/dev/null; then
  echo "ERROR: review artifact inputs contain key-like secrets"
  exit 1
fi

if unzip -l "$ZIPNAME" 2>/dev/null | grep -qiE '\.env$|id_rsa|\.pem$|\.key$|node_modules/|target/|dist/'; then
  echo "ERROR: review artifact contains excluded files"
  exit 1
fi

SIZE=$(ls -lh "$ZIPNAME" | awk '{print $5}')
echo "Review artifact created: $(pwd)/$ZIPNAME ($SIZE)"
