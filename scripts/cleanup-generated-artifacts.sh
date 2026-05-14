#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

APPLY=false
INCLUDE_ZIPS=false
INCLUDE_SCREENSHOTS=false
INCLUDE_LOGS=false
INCLUDE_BUILD=false
INCLUDE_PLAYWRIGHT_STATE=false
INCLUDE_DEPENDENCIES=false

usage() {
  cat <<'EOF'
Usage:
  ./scripts/cleanup-generated-artifacts.sh
  ./scripts/cleanup-generated-artifacts.sh --apply --include-zips --include-screenshots --include-logs --include-build --include-playwright-state --include-dependencies

Default mode is dry-run. By default the script lists only safe generated directories such as Playwright outputs.

Flags:
  --apply                Delete matched paths instead of listing them
  --include-zips         Include generated *.zip files
  --include-screenshots  Include artifacts/ui-overview screenshots and manifest
  --include-logs         Include artifacts/logs plus repo logs/ and proof-matrix-results/
  --include-build        Include target/ plus desktop/web build outputs
  --include-playwright-state
                         Include .playwright-mcp/ local browser state
  --include-dependencies Include node_modules/ dependency caches
  --help                 Show this message
EOF
}

note() {
  echo "$*"
}

die() {
  echo "ERROR: $*" >&2
  exit 1
}

declare -a TARGETS=()
declare -A SEEN=()

add_path() {
  local path="$1"
  [ -e "$path" ] || return 0
  if [[ -n "${SEEN[$path]:-}" ]]; then
    return 0
  fi
  SEEN[$path]=1
  TARGETS+=("$path")
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --apply)
      APPLY=true
      ;;
    --include-zips)
      INCLUDE_ZIPS=true
      ;;
    --include-screenshots)
      INCLUDE_SCREENSHOTS=true
      ;;
    --include-logs)
      INCLUDE_LOGS=true
      ;;
    --include-build)
      INCLUDE_BUILD=true
      ;;
    --include-playwright-state)
      INCLUDE_PLAYWRIGHT_STATE=true
      ;;
    --include-dependencies)
      INCLUDE_DEPENDENCIES=true
      ;;
    --help)
      usage
      exit 0
      ;;
    *)
      die "unknown argument: $1"
      ;;
  esac
  shift
done

add_path "apps/web/test-results"
add_path "apps/web/playwright-report"

if [ "$INCLUDE_ZIPS" = true ]; then
  while IFS= read -r path; do
    add_path "$path"
  done < <(find . -type f -name '*.zip' -not -path './.git/*' | sort)
fi

if [ "$INCLUDE_SCREENSHOTS" = true ]; then
  while IFS= read -r path; do
    add_path "$path"
  done < <(find artifacts/ui-overview -maxdepth 1 \( -name '*.png' -o -name 'screenshot-manifest.json' \) 2>/dev/null | sort)
fi

if [ "$INCLUDE_LOGS" = true ]; then
  add_path "logs"
  add_path "proof-matrix-results"
  while IFS= read -r path; do
    add_path "$path"
  done < <(find artifacts/logs -maxdepth 1 \( -name '*.json' -o -name '*.log' \) 2>/dev/null | sort)
fi

if [ "$INCLUDE_BUILD" = true ]; then
  add_path "target"
  add_path "apps/desktop/src-tauri/target"
  add_path "apps/desktop/dist"
  add_path "apps/web/dist"
fi

if [ "$INCLUDE_PLAYWRIGHT_STATE" = true ]; then
  add_path ".playwright-mcp"
fi

if [ "$INCLUDE_DEPENDENCIES" = true ]; then
  add_path "apps/desktop/node_modules"
  add_path "apps/web/node_modules"
fi

if [ "${#TARGETS[@]}" -eq 0 ]; then
  note "No generated artifacts matched the selected categories."
  exit 0
fi

if [ "$APPLY" = false ]; then
  note "Dry run: generated artifacts that can be removed"
  for path in "${TARGETS[@]}"; do
    note "$path"
  done
  exit 0
fi

note "Removing generated artifacts"
for path in "${TARGETS[@]}"; do
  rm -rf -- "$path"
  note "$path"
done