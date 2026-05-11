#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

FAST=false
SKIP_WEB=false
SKIP_PROOFS=false
FULL_RUST=false
RUN_CLIPPY=false
LOG_DIR=""
SUMMARY_JSON=""
GLOBAL_TIMEOUT=""
RUST_TEST_THREADS_VALUE=""

usage() {
  cat <<'EOF'
Usage: ./scripts/normal-verify.sh [options]

Options:
  --fast               Run the lighter normal-mode subset
  --skip-web           Skip apps/web typecheck
  --skip-proofs        Skip normal-mode proof scripts
  --full-rust          Include cargo test --all
  --clippy             Include cargo clippy --all-targets -- -D warnings
  --serial-rust        Run Rust test steps with RUST_TEST_THREADS=1
  --rust-test-threads N
                       Run Rust test steps with RUST_TEST_THREADS=N
  --log-dir PATH       Write step logs under PATH instead of logs/normal-verify/<timestamp>
  --timeout SECONDS    Override the default timeout for each step
  --summary-json PATH  Write a JSON summary to PATH
  --help               Show this help text
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --fast)
      FAST=true
      ;;
    --skip-web)
      SKIP_WEB=true
      ;;
    --skip-proofs)
      SKIP_PROOFS=true
      ;;
    --full-rust)
      FULL_RUST=true
      ;;
    --clippy)
      RUN_CLIPPY=true
      ;;
    --serial-rust)
      RUST_TEST_THREADS_VALUE="1"
      ;;
    --rust-test-threads)
      [[ $# -ge 2 ]] || { echo "missing value for --rust-test-threads" >&2; exit 2; }
      [[ "$2" =~ ^[1-9][0-9]*$ ]] || { echo "--rust-test-threads requires a positive integer" >&2; exit 2; }
      RUST_TEST_THREADS_VALUE="$2"
      shift
      ;;
    --log-dir)
      [[ $# -ge 2 ]] || { echo "missing value for --log-dir" >&2; exit 2; }
      LOG_DIR="$2"
      shift
      ;;
    --summary-json)
      [[ $# -ge 2 ]] || { echo "missing value for --summary-json" >&2; exit 2; }
      SUMMARY_JSON="$2"
      shift
      ;;
    --timeout)
      [[ $# -ge 2 ]] || { echo "missing value for --timeout" >&2; exit 2; }
      GLOBAL_TIMEOUT="$2"
      shift
      ;;
    --help)
      usage
      exit 0
      ;;
    *)
      echo "unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

timestamp() {
  date +"%Y%m%d-%H%M%S"
}

slugify() {
  printf '%s' "$1" | tr '[:upper:]' '[:lower:]' | tr ' /:' '---' | tr -cd 'a-z0-9._-'
}

step_timeout() {
  local default_timeout="$1"
  if [[ -n "$GLOBAL_TIMEOUT" ]]; then
    printf '%s' "$GLOBAL_TIMEOUT"
  else
    printf '%s' "$default_timeout"
  fi
}

RUNNER=(python3 "$ROOT/scripts/run-with-timeout.py")
LOG_ROOT="${LOG_DIR:-$ROOT/logs/normal-verify/$(timestamp)}"
mkdir -p "$LOG_ROOT"
SUMMARY_TSV="$(mktemp)"
trap 'rm -f "$SUMMARY_TSV"' EXIT

rust_test_threads_label() {
  if [[ -n "$RUST_TEST_THREADS_VALUE" ]]; then
    printf '%s' "$RUST_TEST_THREADS_VALUE"
  else
    printf 'default'
  fi
}

TOTAL_STEPS=0
CURRENT_STEP=0

count_step() {
  TOTAL_STEPS=$((TOTAL_STEPS + 1))
}

count_step
if [[ "$FAST" != true ]]; then
  count_step
fi
count_step
if [[ "$RUN_CLIPPY" == true ]]; then
  count_step
fi
count_step
if [[ "$FAST" != true ]]; then
  count_step
fi
if [[ "$FULL_RUST" == true ]]; then
  count_step
fi
count_step
if [[ "$SKIP_PROOFS" != true ]]; then
  count_step
  count_step
  count_step
  count_step
  if [[ "$FAST" != true ]]; then
    count_step
  fi
fi
if [[ "$SKIP_WEB" != true ]]; then
  count_step
fi

append_summary() {
  local label="$1"
  local status="$2"
  local elapsed="$3"
  local log_path="$4"
  printf '%s\t%s\t%s\t%s\n' "$label" "$status" "$elapsed" "$log_path" >> "$SUMMARY_TSV"
}

write_summary_json() {
  local status="$1"
  local output_path="$2"
  mkdir -p "$(dirname "$output_path")"
  python3 - "$SUMMARY_TSV" "$output_path" "$status" <<'PY'
import json
import pathlib
import sys

tsv_path = pathlib.Path(sys.argv[1])
output_path = pathlib.Path(sys.argv[2])
overall_status = sys.argv[3]
steps = []
for line in tsv_path.read_text(encoding="utf-8").splitlines():
    label, status, elapsed, log_path = line.split("\t")
    steps.append({
        "label": label,
        "status": status,
        "elapsed_seconds": float(elapsed),
        "log_path": log_path,
    })
output_path.write_text(
    json.dumps({"status": overall_status, "steps": steps}, indent=2) + "\n",
    encoding="utf-8",
)
PY
}

print_summary() {
  echo
  echo "=== Normal Verify Summary ==="
  printf '%-38s %-8s %-10s %s\n' "step" "status" "elapsed" "log"
  while IFS=$'\t' read -r label status elapsed log_path; do
    printf '%-38s %-8s %-10s %s\n' "$label" "$status" "${elapsed}s" "$log_path"
  done < "$SUMMARY_TSV"
}

run_step() {
  local label="$1"
  local default_timeout="$2"
  local cwd="$3"
  shift 3

  CURRENT_STEP=$((CURRENT_STEP + 1))
  local log_path="$LOG_ROOT/$(printf '%02d' "$CURRENT_STEP")-$(slugify "$label").log"
  local timeout_value
  timeout_value="$(step_timeout "$default_timeout")"

  echo
  echo "[$CURRENT_STEP/$TOTAL_STEPS] $label"

  local started_at finished_at elapsed rc status
  started_at="$(python3 -c 'import time; print(time.monotonic())')"
  if "${RUNNER[@]}" --timeout "$timeout_value" --tail-lines 80 --cwd "$cwd" --log "$log_path" --label "$label" -- "$@"; then
    rc=0
    status="PASS"
  else
    rc=$?
    status="FAIL"
  fi
  finished_at="$(python3 -c 'import time; print(time.monotonic())')"
  elapsed="$(python3 - "$started_at" "$finished_at" <<'PY'
import sys
print(f"{float(sys.argv[2]) - float(sys.argv[1]):.1f}")
PY
)"
  append_summary "$label" "$status" "$elapsed" "$log_path"

  if [[ "$rc" -ne 0 ]]; then
    echo
    echo "$label failed; showing log tail from $log_path"
    tail -n 80 "$log_path" || true
    print_summary
    if [[ -n "$SUMMARY_JSON" ]]; then
      write_summary_json "FAIL" "$SUMMARY_JSON"
    fi
    exit "$rc"
  fi
}

run_rust_test_step() {
  local label="$1"
  local default_timeout="$2"
  local cwd="$3"
  shift 3

  if [[ -n "$RUST_TEST_THREADS_VALUE" ]]; then
    run_step "$label" "$default_timeout" "$cwd" env "RUST_TEST_THREADS=$RUST_TEST_THREADS_VALUE" "$@"
  else
    run_step "$label" "$default_timeout" "$cwd" "$@"
  fi
}

CORTEX_BIN_PATH="$ROOT/target/debug/cortex"

echo "Rust test threads: $(rust_test_threads_label)"

run_step "cargo check --workspace" 900 "$ROOT" cargo check --workspace
if [[ "$FAST" != true ]]; then
  run_step "cargo fmt --all -- --check" 600 "$ROOT" cargo fmt --all -- --check
fi
run_step "cargo build --bin cortex" 1200 "$ROOT" cargo build --bin cortex

if [[ ! -x "$CORTEX_BIN_PATH" ]]; then
  echo "expected built cortex binary at $CORTEX_BIN_PATH" >&2
  exit 1
fi

if [[ "$RUN_CLIPPY" == true ]]; then
  run_step "cargo clippy --all-targets -- -D warnings" 1800 "$ROOT" cargo clippy --all-targets -- -D warnings
fi

run_rust_test_step "cargo test -p cortex-cli partner_workflow" 900 "$ROOT" cargo test -p cortex-cli partner_workflow
if [[ "$FAST" != true ]]; then
  run_rust_test_step "cargo test -p cortex-cli token_bench" 900 "$ROOT" cargo test -p cortex-cli token_bench
fi
if [[ "$FULL_RUST" == true ]]; then
  run_rust_test_step "cargo test --all" 2400 "$ROOT" cargo test --all
fi
run_rust_test_step "cargo test -p cortex-mcp" 900 "$ROOT" cargo test -p cortex-mcp

if [[ "$SKIP_PROOFS" != true ]]; then
  run_step "partner-command-surface-proof.sh" 900 "$ROOT" env "CORTEX_BIN=$CORTEX_BIN_PATH" ./scripts/partner-command-surface-proof.sh
  run_step "partner-context-budget-proof.sh" 900 "$ROOT" env "CORTEX_BIN=$CORTEX_BIN_PATH" ./scripts/partner-context-budget-proof.sh
  run_step "dashboard-partner-api-proof.sh" 900 "$ROOT" env "CORTEX_BIN=$CORTEX_BIN_PATH" ./scripts/dashboard-partner-api-proof.sh
  run_step "dashboard-snapshot-api-proof.sh" 900 "$ROOT" env "CORTEX_BIN=$CORTEX_BIN_PATH" ./scripts/dashboard-snapshot-api-proof.sh
  if [[ "$FAST" != true ]]; then
    run_step "token-optimization-proof.sh" 1200 "$ROOT" env "CORTEX_BIN=$CORTEX_BIN_PATH" ./scripts/token-optimization-proof.sh
  fi
fi

if [[ "$SKIP_WEB" != true ]]; then
  run_step "apps/web npm run typecheck" 600 "$ROOT/apps/web" npm run typecheck
fi

print_summary
if [[ -n "$SUMMARY_JSON" ]]; then
  write_summary_json "PASS" "$SUMMARY_JSON"
fi
