#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
SAFE_RUN=("$ROOT/scripts/safe-run.sh")

usage() {
  cat <<'EOF'
Usage:
  ./scripts/rust-matrix-safe.sh
  ./scripts/rust-matrix-safe.sh --self-test

Runs the Rust matrix as separate safe-run steps:
  cargo fmt --all -- --check
  cargo clippy --all-targets -- -D warnings
  cargo test --all
EOF
}

join_command() {
  local quoted=()
  for arg in "$@"; do
    quoted+=("$(printf '%q' "$arg")")
  done
  printf '%s\n' "${quoted[*]}"
}

run_step() {
  local label="$1"
  local timeout_seconds="$2"
  local log_path="$3"
  shift 3
  local command=("$@")

  set +e
  "${SAFE_RUN[@]}" --label "$label" --timeout "$timeout_seconds" --log "$log_path" --cwd "$ROOT" -- "${command[@]}"
  local rc=$?
  set -e

  if [[ $rc -ne 0 ]]; then
    echo "RUST MATRIX FAILURE"
    echo "command: $(join_command "${command[@]}")"
    echo "log: $log_path"
    echo "LAST 60 LINES"
    tail -n 60 "$log_path" || true
    exit "$rc"
  fi
}

run_self_test() {
  local tmpdir
  tmpdir=$(mktemp -d)
  trap 'rm -rf "$tmpdir"' RETURN

  local output rc

  output=$("${SAFE_RUN[@]}" --label rust-matrix-self-test-pass --timeout 5 --log "$tmpdir/pass.log" --cwd "$ROOT" -- python3 -c 'print("pass")' 2>&1)
  rc=$?
  [[ $rc -eq 0 ]] || { echo "rust-matrix-safe self-test pass case failed: rc=$rc" >&2; echo "$output" >&2; return 1; }

  set +e
  output=$("${SAFE_RUN[@]}" --label rust-matrix-self-test-timeout --timeout 1 --log "$tmpdir/timeout.log" --cwd "$ROOT" -- sleep 2 2>&1)
  rc=$?
  set -e
  [[ $rc -eq 124 ]] || { echo "rust-matrix-safe self-test timeout case failed: rc=$rc" >&2; echo "$output" >&2; return 1; }

  set +e
  output=$("${SAFE_RUN[@]}" --label rust-matrix-self-test-fail --timeout 5 --log "$tmpdir/fail.log" --cwd "$ROOT" -- python3 -c 'import sys; sys.exit(7)' 2>&1)
  rc=$?
  set -e
  [[ $rc -eq 7 ]] || { echo "rust-matrix-safe self-test failure case failed: rc=$rc" >&2; echo "$output" >&2; return 1; }

  [[ -f "$tmpdir/pass.log" && -f "$tmpdir/timeout.log" && -f "$tmpdir/fail.log" ]] || {
    echo "rust-matrix-safe self-test expected log files were not created" >&2
    return 1
  }

  echo "rust-matrix-safe self-test: PASS"
}

if [[ $# -gt 0 ]]; then
  case "$1" in
    --self-test)
      run_self_test
      exit 0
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
fi

run_step "cargo fmt --all -- --check" 120 /tmp/cortex-rust-matrix-fmt.out cargo fmt --all -- --check
run_step "cargo clippy --all-targets -- -D warnings" 900 /tmp/cortex-rust-matrix-clippy.out cargo clippy --all-targets -- -D warnings
run_step "cargo test --all" 1200 /tmp/cortex-rust-matrix-test-all.out cargo test --all

echo "rust-matrix-safe: PASS"