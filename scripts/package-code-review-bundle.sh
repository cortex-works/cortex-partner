#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

MAX_FILE_BYTES=$((250 * 1024))
WARN_ZIP_BYTES=$((200 * 1024))
FAIL_ZIP_BYTES=$((500 * 1024))
HEAD_SHA="$(git rev-parse HEAD)"
SHORT_SHA="$(git rev-parse --short HEAD)"

die() {
  echo "ERROR: $*" >&2
  exit 1
}

note() {
  echo "$*"
}

secret_marker_pattern() {
  local parts=(
    's''k-[A-Za-z0-9]{20,}'
    'AI''za[0-9A-Za-z_-]{20,}'
    'g''sk_[A-Za-z0-9]{20,}'
    'c''sk_[A-Za-z0-9]{20,}'
    'OPENROUTER''_API_KEY='
    'GROQ''_API_KEY='
    'GEMINI''_API_KEY='
    'CEREBRAS''_API_KEY='
    'BEGIN .*PRIVATE'' KEY'
  )
  local pattern=""
  local part
  for part in "${parts[@]}"; do
    if [ -n "$pattern" ]; then
      pattern+="|"
    fi
    pattern+="$part"
  done
  printf '%s' "$pattern"
}

human_size() {
  local bytes="$1"
  python3 - "$bytes" <<'PY'
import sys

size = int(sys.argv[1])
units = ["B", "KB", "MB", "GB"]
value = float(size)
unit = units[0]
for candidate in units[1:]:
    if value < 1024:
        break
    value /= 1024.0
    unit = candidate
if unit == "B":
    print(f"{int(value)}{unit}")
else:
    print(f"{value:.1f}{unit}")
PY
}

redact_secret_markers_in_file() {
  local path="$1"
  local pattern="$2"
  python3 - "$path" "$pattern" <<'PY'
import pathlib
import re
import sys

path = pathlib.Path(sys.argv[1])
pattern = re.compile(sys.argv[2])
text = path.read_text(encoding="utf-8")
text = pattern.sub("[REDACTED_SECRET_PATTERN]", text)
path.write_text(text, encoding="utf-8")
PY
}

ensure_cmd() {
  command -v "$1" >/dev/null 2>&1 || die "missing required command: $1"
}

default_base_ref() {
  if git rev-parse --verify origin/main >/dev/null 2>&1; then
    if [ "$(git rev-list --count origin/main..HEAD)" -gt 0 ]; then
      git merge-base origin/main HEAD
      return
    fi
  fi

  if git rev-parse --verify HEAD~1 >/dev/null 2>&1; then
    git rev-parse HEAD~1
    return
  fi

  git hash-object -t tree /dev/null
}

is_excluded_path() {
  local path="$1"
  case "$path" in
    *.zip|*.png|*.log|*.pem|*.key)
      return 0
      ;;
    .env|.env.*|*/.env|*/.env.*)
      return 0
      ;;
    id_rsa|*/id_rsa)
      return 0
      ;;
    artifacts/*|target/*|node_modules/*|dist/*|test-results/*|playwright-report/*)
      return 0
      ;;
    */node_modules/*|*/dist/*|*/test-results/*|*/playwright-report/*)
      return 0
      ;;
    */artifacts/*|*/target/*)
      return 0
      ;;
  esac
  return 1
}

is_allowlisted_large_file() {
  local path="$1"
  local pattern
  for pattern in ${REVIEW_BUNDLE_ALLOWLIST:-}; do
    case "$path" in
      $pattern)
        return 0
        ;;
    esac
  done
  return 1
}

is_text_file() {
  local path="$1"
  if [ ! -s "$path" ]; then
    return 0
  fi
  grep -Iq . "$path"
}

file_size_bytes() {
  wc -c < "$1" | tr -d '[:space:]'
}

write_list_file() {
  local output="$1"
  shift
  : > "$output"
  local item
  for item in "$@"; do
    printf '%s\n' "$item" >> "$output"
  done
}

ensure_cmd git
ensure_cmd zip
ensure_cmd unzip
ensure_cmd rg
ensure_cmd python3

SECRET_PATTERN="$(secret_marker_pattern)"

BASE_REF_INPUT="${BASE_REF:-}"
if [ -n "$BASE_REF_INPUT" ]; then
  BASE_REF_RESOLVED="$(git rev-parse "$BASE_REF_INPUT")"
  BASE_REF_LABEL="$BASE_REF_INPUT"
else
  BASE_REF_RESOLVED="$(default_base_ref)"
  BASE_REF_LABEL="$BASE_REF_RESOLVED"
fi

OUT_PATH="${OUT:-$ROOT/cortex-partner-code-review-${SHORT_SHA}.zip}"
case "$OUT_PATH" in
  /*) ;;
  *) OUT_PATH="$ROOT/$OUT_PATH" ;;
esac

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
STAGE_DIR="$TMP_DIR/review-bundle"
mkdir -p "$STAGE_DIR/git_truth" "$STAGE_DIR/changed_files"

CHANGED_ALL=()
while IFS= read -r -d '' path; do
  CHANGED_ALL+=("$path")
done < <(git diff --name-only -z "$BASE_REF_RESOLVED..HEAD")

INCLUDED_FILES=()
OMITTED_NOTES=()
for path in "${CHANGED_ALL[@]}"; do
  if is_excluded_path "$path"; then
    OMITTED_NOTES+=("$path | excluded by path rule")
    continue
  fi
  if ! git ls-files --error-unmatch -- "$path" >/dev/null 2>&1; then
    OMITTED_NOTES+=("$path | not tracked in HEAD")
    continue
  fi
  if [ ! -f "$path" ]; then
    OMITTED_NOTES+=("$path | deleted or non-regular file")
    continue
  fi

  size_bytes="$(file_size_bytes "$path")"
  if [ "$size_bytes" -gt "$MAX_FILE_BYTES" ] && ! is_allowlisted_large_file "$path"; then
    OMITTED_NOTES+=("$path | exceeds 250KB")
    continue
  fi
  if ! is_text_file "$path"; then
    OMITTED_NOTES+=("$path | binary or non-text file")
    continue
  fi

  INCLUDED_FILES+=("$path")
  mkdir -p "$STAGE_DIR/changed_files/$(dirname "$path")"
  cp "$path" "$STAGE_DIR/changed_files/$path"
done

printf '%s\n' "$HEAD_SHA" > "$STAGE_DIR/git_truth/head.txt"
printf '%s\n' "$BASE_REF_LABEL" > "$STAGE_DIR/git_truth/base_ref.txt"
write_list_file "$STAGE_DIR/git_truth/changed_files.txt" "${INCLUDED_FILES[@]}"
git log --oneline "$BASE_REF_RESOLVED..HEAD" > "$STAGE_DIR/git_truth/commit_log.txt"
git diff --stat "$BASE_REF_RESOLVED..HEAD" -- "${INCLUDED_FILES[@]}" > "$STAGE_DIR/git_truth/diffstat.txt"
git diff --no-ext-diff "$BASE_REF_RESOLVED..HEAD" -- "${INCLUDED_FILES[@]}" > "$STAGE_DIR/git_truth/diff.patch"
redact_secret_markers_in_file "$STAGE_DIR/git_truth/diff.patch" "$SECRET_PATTERN"

SECRET_SCAN_INPUTS=("$STAGE_DIR/git_truth/diff.patch")
for path in "${INCLUDED_FILES[@]}"; do
  SECRET_SCAN_INPUTS+=("$path")
done
if [ "${#SECRET_SCAN_INPUTS[@]}" -gt 0 ] && rg -n "$SECRET_PATTERN" "${SECRET_SCAN_INPUTS[@]}" >/dev/null 2>&1; then
  die "secret-like material detected in review bundle inputs"
fi

{
  echo "# Code Review Bundle"
  echo ""
  echo "- Head: $HEAD_SHA"
  echo "- Base ref: $BASE_REF_LABEL"
  echo "- Diff range: $BASE_REF_RESOLVED..HEAD"
  echo "- Included changed files: ${#INCLUDED_FILES[@]}"
  echo "- Total changed paths in git diff: ${#CHANGED_ALL[@]}"
  echo "- Output zip: $(basename "$OUT_PATH")"
  echo ""
  echo "## Included Files"
  if [ "${#INCLUDED_FILES[@]}" -eq 0 ]; then
    echo "- none"
  else
    for path in "${INCLUDED_FILES[@]}"; do
      echo "- $path"
    done
  fi
  echo ""
  echo "## Omitted Paths"
  if [ "${#OMITTED_NOTES[@]}" -eq 0 ]; then
    echo "- none"
  else
    for note_line in "${OMITTED_NOTES[@]}"; do
      echo "- $note_line"
    done
  fi
  echo ""
  echo "## Bundle Rules"
  echo "- Excludes artifacts, screenshots, logs, zips, build outputs, env files, secrets, and files larger than 250KB unless explicitly allowlisted."
  echo "- git_truth/diff.patch redacts secret-like marker shapes before packaging."
  echo "- Default output is a code-review-only zip for normal development work."
} > "$STAGE_DIR/REVIEW_MANIFEST.md"

rm -f "$OUT_PATH"
(cd "$STAGE_DIR" && zip -qr "$OUT_PATH" REVIEW_MANIFEST.md git_truth changed_files)

ZIP_BYTES="$(file_size_bytes "$OUT_PATH")"
ZIP_SIZE="$(human_size "$ZIP_BYTES")"

if [ "$ZIP_BYTES" -gt "$WARN_ZIP_BYTES" ]; then
  note "WARN: review bundle size is $ZIP_SIZE"
fi
if [ "$ZIP_BYTES" -gt "$FAIL_ZIP_BYTES" ] && [ "${ALLOW_LARGE_REVIEW_BUNDLE:-false}" != "true" ]; then
  die "review bundle exceeds 500KB: $ZIP_SIZE"
fi

unzip -l "$OUT_PATH" >/dev/null

if unzip -l "$OUT_PATH" 2>/dev/null | grep -qE '(^|[[:space:]])(artifacts/|target/|node_modules/|dist/|test-results/|playwright-report/)|\.env$|\.png$|\.log$|\.zip$|id_rsa|\.pem$|\.key$'; then
  die "bundle contains excluded paths"
fi

manifest_count="$(wc -l < "$STAGE_DIR/git_truth/changed_files.txt" | tr -d '[:space:]')"
zip_count="$(unzip -l "$OUT_PATH" | awk '/ changed_files\// && $4 !~ /\/$/ {count++} END {print count+0}')"
if [ "$manifest_count" != "$zip_count" ]; then
  die "bundle changed_files count mismatch: manifest=$manifest_count zip=$zip_count"
fi

case "$OUT_PATH" in
  "$ROOT"/*)
    OUT_REL="${OUT_PATH#$ROOT/}"
    if git ls-files --error-unmatch -- "$OUT_REL" >/dev/null 2>&1; then
      die "output zip is tracked by git: $OUT_REL"
    fi
    ;;
esac

note "Code review bundle: $OUT_PATH"
note "Changed files included: $manifest_count"
note "Bundle size: $ZIP_SIZE"