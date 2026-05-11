#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

DEFAULT_FULL_FILE_MAX_BYTES=120000
FULL_FILE_MAX_BYTES="${REVIEW_FULL_FILE_MAX_BYTES:-$DEFAULT_FULL_FILE_MAX_BYTES}"
FULL_FILE_HARD_MAX_BYTES=$((250 * 1024))
WARN_ZIP_BYTES=$((200 * 1024))
FAIL_ZIP_BYTES=$((500 * 1024))
HEAD_SHA="$(git rev-parse HEAD)"
SHORT_SHA="$(git rev-parse --short HEAD)"
SELF_TEST=false

if [ "${1:-}" = "--self-test" ]; then
  SELF_TEST=true
  shift
fi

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
    'OPENROUTER''_API_KEY=["'"'"']?sk-[A-Za-z0-9_-]{16,}'
    'GROQ''_API_KEY=["'"'"']?gsk_[A-Za-z0-9]{16,}'
    'GEMINI''_API_KEY=["'"'"']?AI''za[0-9A-Za-z_-]{16,}'
    'CEREBRAS''_API_KEY=["'"'"']?c''sk_[A-Za-z0-9]{16,}'
    '-----BEGIN [A-Z ]*PRIVATE'' KEY-----'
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

format_file_stat() {
  local path="$1"
  local size_bytes="$2"
  if [ -z "$path" ]; then
    printf '%s' "none"
    return
  fi
  printf '%s (%s)' "$path" "$(human_size "$size_bytes")"
}

should_package_patch_only() {
  local path="$1"
  local size_bytes="$2"

  if [ "$size_bytes" -gt "$FULL_FILE_HARD_MAX_BYTES" ]; then
    return 0
  fi
  if [ "$size_bytes" -le "$FULL_FILE_MAX_BYTES" ]; then
    return 1
  fi
  if is_allowlisted_large_file "$path"; then
    return 1
  fi

  return 0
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

tracked_in_treeish() {
  local treeish="$1"
  local path="$2"
  git cat-file -e "$treeish:$path" >/dev/null 2>&1
}

is_tracked_changed_path() {
  local path="$1"
  tracked_in_treeish HEAD "$path" || tracked_in_treeish "$BASE_REF_RESOLVED" "$path"
}

write_redacted_patch_for_path() {
  local path="$1"
  local output="$2"
  mkdir -p "$(dirname "$output")"
  git diff --no-ext-diff "$BASE_REF_RESOLVED..HEAD" -- "$path" > "$output"
  redact_secret_markers_in_file "$output" "$SECRET_PATTERN"
}

patch_has_diff_content() {
  local path="$1"
  [ -s "$path" ] && grep -q '^diff --git ' "$path"
}

patch_is_binary_only() {
  local path="$1"
  grep -qE '^(GIT binary patch|Binary files )' "$path"
}

manifest_entry() {
  local path="$1"
  local included_full_file="$2"
  local omitted_full_file="$3"
  local patch_included="$4"
  local reason="$5"
  local size_bytes="$6"
  local patch_path="$7"
  local line="$path | included_full_file=$included_full_file | omitted_full_file=$omitted_full_file | patch_included=$patch_included | reason=$reason"
  if [ -n "$size_bytes" ]; then
    line+=" | size_bytes=$size_bytes"
  fi
  if [ -n "$patch_path" ]; then
    line+=" | patch_path=$patch_path"
  fi
  printf '%s' "$line"
}

zip_list_entries() {
  local path="$1"
  python3 - "$path" <<'PY'
import sys
import zipfile

with zipfile.ZipFile(sys.argv[1]) as archive:
    for name in archive.namelist():
        print(name)
PY
}

zip_has_entry() {
  local path="$1"
  local entry="$2"
  python3 - "$path" "$entry" <<'PY'
import sys
import zipfile

zip_path, entry = sys.argv[1:3]
with zipfile.ZipFile(zip_path) as archive:
    raise SystemExit(0 if entry in archive.namelist() else 1)
PY
}

run_self_test() {
  local self_zip large_paths diff_listing
  self_zip="$(mktemp "${TMPDIR:-/tmp}/cortex-review-self-test.XXXXXX")"
  self_zip="${self_zip}.zip"
  trap 'rm -f "$self_zip"' RETURN

  OUT="$self_zip" REVIEW_BUNDLE_SELF_TEST_RUNNING=true BASE_REF="$BASE_REF_RESOLVED" "$0"

  unzip -l "$self_zip" >/dev/null
  unzip -p "$self_zip" REVIEW_MANIFEST.md | rg -q 'included_full_file=|patch_included=' \
    || die "self-test: manifest does not include coverage metadata"

  large_paths=()
  while IFS= read -r -d '' path; do
    if is_excluded_path "$path" || ! is_tracked_changed_path "$path" || [ ! -f "$path" ]; then
      continue
    fi
    if ! is_text_file "$path"; then
      continue
    fi
    size_bytes="$(file_size_bytes "$path")"
    if should_package_patch_only "$path" "$size_bytes"; then
      large_paths+=("$path")
    fi
  done < <(git diff --name-only -z "$BASE_REF_RESOLVED..HEAD")

  diff_listing="$(zip_list_entries "$self_zip")"
  local path
  for path in "${large_paths[@]}"; do
    printf '%s\n' "$diff_listing" | rg -F "git_truth/large_file_patches/$path.patch" >/dev/null \
      || die "self-test: missing patch-only entry for large file $path"
    unzip -p "$self_zip" REVIEW_MANIFEST.md | rg -F "$path | included_full_file=false | omitted_full_file=true | patch_included=true | reason=file_exceeds_review_full_copy_threshold" >/dev/null \
      || die "self-test: manifest missing patch coverage note for $path"
  done

  note "Self-test passed"
}

ensure_cmd git
ensure_cmd zip
ensure_cmd unzip
ensure_cmd rg
ensure_cmd python3

case "$FULL_FILE_MAX_BYTES" in
  ''|*[!0-9]*)
    die "REVIEW_FULL_FILE_MAX_BYTES must be a positive integer byte count"
    ;;
esac
if [ "$FULL_FILE_MAX_BYTES" -le 0 ]; then
  die "REVIEW_FULL_FILE_MAX_BYTES must be greater than zero"
fi
if [ "$FULL_FILE_MAX_BYTES" -gt "$FULL_FILE_HARD_MAX_BYTES" ]; then
  die "REVIEW_FULL_FILE_MAX_BYTES must be <= $FULL_FILE_HARD_MAX_BYTES"
fi

SECRET_PATTERN="$(secret_marker_pattern)"

BASE_REF_INPUT="${BASE_REF:-}"
if [ -n "$BASE_REF_INPUT" ]; then
  BASE_REF_RESOLVED="$(git rev-parse "$BASE_REF_INPUT")"
  BASE_REF_LABEL="$BASE_REF_INPUT"
else
  BASE_REF_RESOLVED="$(default_base_ref)"
  BASE_REF_LABEL="$BASE_REF_RESOLVED"
fi

if [ "$SELF_TEST" = true ] && [ "${REVIEW_BUNDLE_SELF_TEST_RUNNING:-false}" != "true" ]; then
  run_self_test
  exit 0
fi

OUT_PATH="${OUT:-$ROOT/cortex-partner-code-review-${SHORT_SHA}.zip}"
case "$OUT_PATH" in
  /*) ;;
  *) OUT_PATH="$ROOT/$OUT_PATH" ;;
esac

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
STAGE_DIR="$TMP_DIR/review-bundle"
mkdir -p "$STAGE_DIR/git_truth" "$STAGE_DIR/git_truth/large_file_patches" "$STAGE_DIR/changed_files"

CHANGED_ALL=()
while IFS= read -r -d '' path; do
  CHANGED_ALL+=("$path")
done < <(git diff --name-only -z "$BASE_REF_RESOLVED..HEAD")

INCLUDED_FILES=()
PATCH_ONLY_FILES=()
METADATA_ONLY_FILES=()
REVIEW_DIFF_FILES=()
PATCH_SCAN_FILES=()
COVERAGE_LINES=()
COVERAGE_ERRORS=()
LARGEST_COPIED_FILE=""
LARGEST_COPIED_FILE_BYTES=0
LARGEST_PATCH_ONLY_FILE=""
LARGEST_PATCH_ONLY_FILE_BYTES=0
for path in "${CHANGED_ALL[@]}"; do
  if is_excluded_path "$path"; then
    METADATA_ONLY_FILES+=("$path")
    COVERAGE_LINES+=("$(manifest_entry "$path" false true false excluded_by_path_rule "" "")")
    continue
  fi
  if ! is_tracked_changed_path "$path"; then
    METADATA_ONLY_FILES+=("$path")
    COVERAGE_LINES+=("$(manifest_entry "$path" false true false not_tracked_in_diff_range "" "")")
    continue
  fi
  REVIEW_DIFF_FILES+=("$path")

  size_bytes=""
  if [ -f "$path" ]; then
    size_bytes="$(file_size_bytes "$path")"
  fi

  if [ ! -f "$path" ]; then
    METADATA_ONLY_FILES+=("$path")
    COVERAGE_LINES+=("$(manifest_entry "$path" false true true deleted_or_non_regular_file "" "git_truth/diff.patch")")
    continue
  fi

  if ! is_text_file "$path"; then
    METADATA_ONLY_FILES+=("$path")
    COVERAGE_LINES+=("$(manifest_entry "$path" false true false binary_or_non_text_file "$size_bytes" "")")
    continue
  fi

  if should_package_patch_only "$path" "$size_bytes"; then
    patch_rel="git_truth/large_file_patches/$path.patch"
    patch_abs="$STAGE_DIR/$patch_rel"
    write_redacted_patch_for_path "$path" "$patch_abs"
    if patch_has_diff_content "$patch_abs" && ! patch_is_binary_only "$patch_abs"; then
      PATCH_ONLY_FILES+=("$path")
      PATCH_SCAN_FILES+=("$patch_abs")
      if [ "$size_bytes" -ge "$LARGEST_PATCH_ONLY_FILE_BYTES" ]; then
        LARGEST_PATCH_ONLY_FILE="$path"
        LARGEST_PATCH_ONLY_FILE_BYTES="$size_bytes"
      fi
      COVERAGE_LINES+=("$(manifest_entry "$path" false true true file_exceeds_review_full_copy_threshold "$size_bytes" "$patch_rel")")
    else
      rm -f "$patch_abs"
      METADATA_ONLY_FILES+=("$path")
      COVERAGE_LINES+=("$(manifest_entry "$path" false true false file_exceeds_review_full_copy_threshold "$size_bytes" "")")
      COVERAGE_ERRORS+=("$path | changed text file exceeds review full-copy threshold but no patch representation was packaged")
    fi
    continue
  fi

  INCLUDED_FILES+=("$path")
  if [ "$size_bytes" -ge "$LARGEST_COPIED_FILE_BYTES" ]; then
    LARGEST_COPIED_FILE="$path"
    LARGEST_COPIED_FILE_BYTES="$size_bytes"
  fi
  COVERAGE_LINES+=("$(manifest_entry "$path" true false true full_file_included "$size_bytes" "git_truth/diff.patch")")
  mkdir -p "$STAGE_DIR/changed_files/$(dirname "$path")"
  cp "$path" "$STAGE_DIR/changed_files/$path"
done

LARGEST_COPIED_FILE_DISPLAY="$(format_file_stat "$LARGEST_COPIED_FILE" "$LARGEST_COPIED_FILE_BYTES")"
LARGEST_PATCH_ONLY_FILE_DISPLAY="$(format_file_stat "$LARGEST_PATCH_ONLY_FILE" "$LARGEST_PATCH_ONLY_FILE_BYTES")"

printf '%s\n' "$HEAD_SHA" > "$STAGE_DIR/git_truth/head.txt"
printf '%s\n' "$BASE_REF_LABEL" > "$STAGE_DIR/git_truth/base_ref.txt"
write_list_file "$STAGE_DIR/git_truth/changed_files.txt" "${INCLUDED_FILES[@]}"
write_list_file "$STAGE_DIR/git_truth/patch_only_files.txt" "${PATCH_ONLY_FILES[@]}"
write_list_file "$STAGE_DIR/git_truth/metadata_only_files.txt" "${METADATA_ONLY_FILES[@]}"
write_list_file "$STAGE_DIR/git_truth/review_diff_files.txt" "${REVIEW_DIFF_FILES[@]}"
git log --oneline "$BASE_REF_RESOLVED..HEAD" > "$STAGE_DIR/git_truth/commit_log.txt"
if [ "${#REVIEW_DIFF_FILES[@]}" -gt 0 ]; then
  git diff --stat "$BASE_REF_RESOLVED..HEAD" -- "${REVIEW_DIFF_FILES[@]}" > "$STAGE_DIR/git_truth/diffstat.txt"
  git diff --no-ext-diff "$BASE_REF_RESOLVED..HEAD" -- "${REVIEW_DIFF_FILES[@]}" > "$STAGE_DIR/git_truth/diff.patch"
  redact_secret_markers_in_file "$STAGE_DIR/git_truth/diff.patch" "$SECRET_PATTERN"
else
  : > "$STAGE_DIR/git_truth/diffstat.txt"
  : > "$STAGE_DIR/git_truth/diff.patch"
fi

for coverage_error in "${COVERAGE_ERRORS[@]}"; do
  if [ -n "$coverage_error" ]; then
    die "$coverage_error"
  fi
done

SECRET_SCAN_INPUTS=("$STAGE_DIR/git_truth/diff.patch")
for patch_path in "${PATCH_SCAN_FILES[@]}"; do
  SECRET_SCAN_INPUTS+=("$patch_path")
done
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
  echo "- Review-covered changed paths: ${#REVIEW_DIFF_FILES[@]}"
  echo "- Full files copied: ${#INCLUDED_FILES[@]}"
  echo "- Patch-only files: ${#PATCH_ONLY_FILES[@]}"
  echo "- Metadata-only files: ${#METADATA_ONLY_FILES[@]}"
  echo "- Total changed paths in git diff: ${#CHANGED_ALL[@]}"
  echo "- full_file_max_bytes: $FULL_FILE_MAX_BYTES"
  echo "- full_file_hard_max_bytes: $FULL_FILE_HARD_MAX_BYTES"
  echo "- patch_only_threshold_applied=true"
  echo "- Output zip: $(basename "$OUT_PATH")"
  echo ""
  echo "## Bundle Summary"
  echo "- head: $HEAD_SHA"
  echo "- base_ref: $BASE_REF_LABEL"
  echo "- changed_paths: ${#REVIEW_DIFF_FILES[@]}"
  echo "- full_files_copied: ${#INCLUDED_FILES[@]}"
  echo "- patch_only_files: ${#PATCH_ONLY_FILES[@]}"
  echo "- metadata_only_files: ${#METADATA_ONLY_FILES[@]}"
  echo "- full_file_max_bytes: $FULL_FILE_MAX_BYTES"
  echo "- largest_copied_file: $LARGEST_COPIED_FILE_DISPLAY"
  echo "- largest_patch_only_file: $LARGEST_PATCH_ONLY_FILE_DISPLAY"
  echo "- Patch-only files are review-covered by git_truth/large_file_patches."
  echo ""
  echo "## Included Full Files"
  if [ "${#INCLUDED_FILES[@]}" -eq 0 ]; then
    echo "- none"
  else
    for path in "${INCLUDED_FILES[@]}"; do
      echo "- $path"
    done
  fi
  echo ""
  echo "## Patch-Only Files"
  if [ "${#PATCH_ONLY_FILES[@]}" -eq 0 ]; then
    echo "- none"
  else
    for path in "${PATCH_ONLY_FILES[@]}"; do
      echo "- $path"
    done
  fi
  echo ""
  echo "## Metadata-Only Files"
  if [ "${#METADATA_ONLY_FILES[@]}" -eq 0 ]; then
    echo "- none"
  else
    for path in "${METADATA_ONLY_FILES[@]}"; do
      echo "- $path"
    done
  fi
  echo ""
  echo "## Coverage Details"
  if [ "${#COVERAGE_LINES[@]}" -eq 0 ]; then
    echo "- none"
  else
    for note_line in "${COVERAGE_LINES[@]}"; do
      echo "- $note_line"
    done
  fi
  echo ""
  echo "## Bundle Rules"
  echo "- Excludes artifacts, screenshots, logs, zips, build outputs, env files, and key material; changed text files above full_file_max_bytes are patch-only by default."
  echo "- Allowlisted changed text files may still be copied in full only when they stay at or below full_file_hard_max_bytes; otherwise they are patch-only."
  echo "- git_truth/diff.patch keeps the full safe review diff for tracked non-excluded changes and redacts only secret-like marker shapes before packaging."
  echo "- Patch-only files remain reviewable through git_truth/large_file_patches/*.patch and any changed text file omitted from changed_files must still have patch representation in the bundle, or packaging fails."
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

ZIP_ENTRIES="$(zip_list_entries "$OUT_PATH")"

if printf '%s\n' "$ZIP_ENTRIES" | grep -qE '^(artifacts/|target/|node_modules/|dist/|test-results/|playwright-report/)|\.env$|\.png$|\.log$|\.zip$|id_rsa|\.pem$|\.key$'; then
  die "bundle contains excluded paths"
fi

manifest_count="$(wc -l < "$STAGE_DIR/git_truth/changed_files.txt" | tr -d '[:space:]')"
zip_count="$(printf '%s\n' "$ZIP_ENTRIES" | awk '/^changed_files\// && $0 !~ /\/$/ {count++} END {print count+0}')"
if [ "$manifest_count" != "$zip_count" ]; then
  die "bundle changed_files count mismatch: manifest=$manifest_count zip=$zip_count"
fi

for path in "${PATCH_ONLY_FILES[@]}"; do
  if ! zip_has_entry "$OUT_PATH" "git_truth/large_file_patches/$path.patch"; then
    die "bundle missing patch-only entry for large changed file: $path"
  fi
done

case "$OUT_PATH" in
  "$ROOT"/*)
    OUT_REL="${OUT_PATH#$ROOT/}"
    if git ls-files --error-unmatch -- "$OUT_REL" >/dev/null 2>&1; then
      die "output zip is tracked by git: $OUT_REL"
    fi
    ;;
esac

note "Code review bundle: $OUT_PATH"
note "Head: $HEAD_SHA"
note "Base ref: $BASE_REF_LABEL"
note "Review-covered changed paths: ${#REVIEW_DIFF_FILES[@]}"
note "Full files copied: $manifest_count"
note "Patch-only files: ${#PATCH_ONLY_FILES[@]}"
note "Metadata-only files: ${#METADATA_ONLY_FILES[@]}"
note "full_file_max_bytes: $FULL_FILE_MAX_BYTES"
note "Largest copied file: $LARGEST_COPIED_FILE_DISPLAY"
note "Largest patch-only file: $LARGEST_PATCH_ONLY_FILE_DISPLAY"
note "Bundle size: $ZIP_SIZE"