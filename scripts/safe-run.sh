#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
TAIL_LINES=40

usage() {
  cat <<'EOF'
Usage:
  ./scripts/safe-run.sh --label <name> --timeout <seconds> --log <path> [--cwd <path>] -- <command...>
  ./scripts/safe-run.sh --self-test

Behavior:
  - wraps python3 scripts/run-with-timeout.py
  - prints START, command, log path, timeout, PASS/FAIL/TIMEOUT, and the final log tail
  - returns the command exit code, 124 on timeout, and nonzero on wrapper error
EOF
}

join_command() {
  local quoted=()
  for arg in "$@"; do
    quoted+=("$(printf '%q' "$arg")")
  done
  printf '%s\n' "${quoted[*]}"
}

print_log_tail() {
  local log_path="$1"
  echo "LOG TAIL $log_path"
  if [[ -f "$log_path" ]]; then
    tail -n "$TAIL_LINES" "$log_path" || true
  else
    echo "<missing log>"
  fi
}

run_self_test() {
  local tmpdir
  tmpdir=$(mktemp -d)
  trap 'rm -rf "$tmpdir"' RETURN

  local output rc

  output=$("$0" --label self-test-pass --timeout 5 --log "$tmpdir/pass.log" -- sleep 0 2>&1)
  rc=$?
  [[ $rc -eq 0 ]] || { echo "safe-run self-test pass case failed: rc=$rc" >&2; echo "$output" >&2; return 1; }
  [[ -f "$tmpdir/pass.log" ]] || { echo "safe-run self-test pass log missing" >&2; return 1; }
  [[ "$output" == *"START self-test-pass"* ]] || { echo "safe-run self-test missing START output" >&2; return 1; }
  [[ "$output" == *"PASS self-test-pass"* ]] || { echo "safe-run self-test missing PASS output" >&2; return 1; }
  [[ "$output" == *"LOG TAIL $tmpdir/pass.log"* ]] || { echo "safe-run self-test missing log tail output for pass case" >&2; return 1; }

  set +e
  output=$("$0" --label self-test-timeout --timeout 1 --log "$tmpdir/timeout.log" -- sleep 2 2>&1)
  rc=$?
  set -e
  [[ $rc -eq 124 ]] || { echo "safe-run self-test timeout case failed: rc=$rc" >&2; echo "$output" >&2; return 1; }
  [[ -f "$tmpdir/timeout.log" ]] || { echo "safe-run self-test timeout log missing" >&2; return 1; }
  [[ "$output" == *"TIMEOUT self-test-timeout"* ]] || { echo "safe-run self-test missing TIMEOUT output" >&2; return 1; }
  [[ "$output" == *"LOG TAIL $tmpdir/timeout.log"* ]] || { echo "safe-run self-test missing log tail output for timeout case" >&2; return 1; }

  set +e
  output=$("$0" --label self-test-fail --timeout 5 --log "$tmpdir/fail.log" -- python3 -c 'import sys; print("failing"); sys.exit(9)' 2>&1)
  rc=$?
  set -e
  [[ $rc -eq 9 ]] || { echo "safe-run self-test failure case failed: rc=$rc" >&2; echo "$output" >&2; return 1; }
  [[ -f "$tmpdir/fail.log" ]] || { echo "safe-run self-test failure log missing" >&2; return 1; }
  [[ "$output" == *"FAIL self-test-fail (exit=9)"* ]] || { echo "safe-run self-test missing FAIL output" >&2; return 1; }
  [[ "$output" == *"LOG TAIL $tmpdir/fail.log"* ]] || { echo "safe-run self-test missing log tail output for failure case" >&2; return 1; }

  echo "safe-run self-test: PASS"
}

LABEL=""
TIMEOUT_SECONDS=""
LOG_PATH=""
CWD=""
SELF_TEST=false
COMMAND=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --label)
      [[ $# -ge 2 ]] || { echo "missing value for --label" >&2; usage >&2; exit 2; }
      LABEL="$2"
      shift 2
      ;;
    --timeout)
      [[ $# -ge 2 ]] || { echo "missing value for --timeout" >&2; usage >&2; exit 2; }
      TIMEOUT_SECONDS="$2"
      shift 2
      ;;
    --log)
      [[ $# -ge 2 ]] || { echo "missing value for --log" >&2; usage >&2; exit 2; }
      LOG_PATH="$2"
      shift 2
      ;;
    --cwd)
      [[ $# -ge 2 ]] || { echo "missing value for --cwd" >&2; usage >&2; exit 2; }
      CWD="$2"
      shift 2
      ;;
    --self-test)
      SELF_TEST=true
      shift
      ;;
    --help)
      usage
      exit 0
      ;;
    --)
      shift
      COMMAND=("$@")
      break
      ;;
    *)
      echo "unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ "$SELF_TEST" == true ]]; then
  run_self_test
  exit 0
fi

[[ -n "$LABEL" ]] || { echo "--label is required" >&2; usage >&2; exit 2; }
[[ -n "$TIMEOUT_SECONDS" ]] || { echo "--timeout is required" >&2; usage >&2; exit 2; }
[[ "$TIMEOUT_SECONDS" =~ ^[1-9][0-9]*$ ]] || { echo "--timeout must be a positive integer" >&2; exit 2; }
[[ -n "$LOG_PATH" ]] || { echo "--log is required" >&2; usage >&2; exit 2; }
[[ ${#COMMAND[@]} -gt 0 ]] || { echo "command is required after --" >&2; usage >&2; exit 2; }

mkdir -p "$(dirname -- "$LOG_PATH")"

echo "START $LABEL"
echo "command: $(join_command "${COMMAND[@]}")"
echo "log: $LOG_PATH"
echo "timeout_seconds: $TIMEOUT_SECONDS"
if [[ -n "$CWD" ]]; then
  echo "cwd: $CWD"
fi

RUNNER=(python3 "$ROOT/scripts/run-with-timeout.py" --timeout "$TIMEOUT_SECONDS" --tail-lines "$TAIL_LINES" --log "$LOG_PATH" --label "$LABEL")
if [[ -n "$CWD" ]]; then
  RUNNER+=(--cwd "$CWD")
fi
RUNNER+=(--)

set +e
"${RUNNER[@]}" "${COMMAND[@]}"
rc=$?
set -e

case "$rc" in
  0)
    echo "PASS $LABEL"
    ;;
  124)
    echo "TIMEOUT $LABEL"
    ;;
  *)
    echo "FAIL $LABEL (exit=$rc)"
    ;;
esac

print_log_tail "$LOG_PATH"
exit "$rc"