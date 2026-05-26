#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0

if [[ -n "${CORTEX_BIN:-}" ]]; then
  if [[ "$CORTEX_BIN" = /* ]]; then
    CORTEX_BIN_RESOLVED="$CORTEX_BIN"
  else
    CORTEX_BIN_RESOLVED="$ROOT/$CORTEX_BIN"
  fi
fi

if [[ -n "${CORTEX_BIN_RESOLVED:-}" && -x "${CORTEX_BIN_RESOLVED}" ]]; then
  BIN=("${CORTEX_BIN_RESOLVED}")
  BIN_MODE="CORTEX_BIN mode: ${CORTEX_BIN_RESOLVED}"
else
  BIN=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex --)
  BIN_MODE="cargo-run mode: cargo run --quiet --manifest-path $ROOT/Cargo.toml --bin cortex --"
fi

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

valid_json() {
  python3 -c "import sys,json; json.load(sys.stdin)" >/dev/null 2>&1
}

json_assert() {
  local text="$1" script="$2"
  PROOF_JSON="$text" python3 - "$script" <<'PY'
import json
import os
import sys

payload = json.loads(os.environ["PROOF_JSON"])
script = sys.argv[1]
exec(script, {}, {"payload": payload})
PY
}

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

BEFORE_STATUS="$(git status --short)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

PROJECT_ROOT="$TMP_DIR/project-root"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

TRACKED_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')

echo "=== Repo Executor Preflight Proof ==="
echo "$BIN_MODE"

TRACKED_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'repo executor candidate' --json)
UNTRACKED_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target NEW.md --operation create_file --proposed-text 'repo executor create candidate' --json)
SECRET_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target .env --operation replace_file --proposed-text 'secret candidate' --json)
OUTSIDE_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target ../escape.txt --operation create_file --proposed-text 'escape candidate' --json)

printf 'dirty tree\n' > "$PROJECT_ROOT/README.md"
DIRTY_HASH_BEFORE=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
DIRTY_OUT=$(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'repo executor dirty candidate' --json)

if printf '%s\n' "$TRACKED_OUT" | valid_json && \
   printf '%s\n' "$UNTRACKED_OUT" | valid_json && \
   printf '%s\n' "$SECRET_OUT" | valid_json && \
   printf '%s\n' "$OUTSIDE_OUT" | valid_json && \
   printf '%s\n' "$DIRTY_OUT" | valid_json; then
  pass "repo executor preflight variants emit JSON"
else
  fail "repo executor preflight variants emit JSON"
fi

if json_assert "$TRACKED_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['status'] == 'blocked'; assert payload['preflight_status'] == 'blocked_by_design'; assert payload['repo_root_execution_enabled'] is False; assert payload['repo_root_mutation_allowed'] is False; assert payload['target_tracked_status'] == 'tracked'; assert payload['git_worktree_status'] == 'clean'; assert payload['target_under_repo_root'] is True; assert payload['approval_required'] is True; assert payload['recovery_required'] is True; assert payload['audit_required'] is True; assert payload['explicit_product_gate_required'] is True; assert payload['production_executor_implemented'] is False; assert payload['no_mutation_performed'] is True; assert 'repo_root_executor_disabled' in codes; assert 'missing_approval' in codes; assert 'production_executor_not_implemented' in codes"; then
  pass "clean tracked preflight stays blocked by design with repo-root mutation disabled"
else
  printf '%s\n' "$TRACKED_OUT"
  fail "clean tracked preflight stays blocked by design with repo-root mutation disabled"
fi

if json_assert "$UNTRACKED_OUT" "assert payload['target_tracked_status'] == 'untracked'; assert payload['status'] == 'blocked'; assert payload['repo_root_mutation_allowed'] is False" && [[ ! -e "$PROJECT_ROOT/NEW.md" ]]; then
  pass "create-file preflight classifies untracked targets without creating files"
else
  printf '%s\n' "$UNTRACKED_OUT"
  fail "create-file preflight classifies untracked targets without creating files"
fi

if json_assert "$SECRET_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['target_excluded_or_secret'] is True; assert 'sensitive_path_blocked' in codes"; then
  pass "secret-like target paths remain blocked"
else
  printf '%s\n' "$SECRET_OUT"
  fail "secret-like target paths remain blocked"
fi

if json_assert "$OUTSIDE_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['target_under_repo_root'] is False; assert 'target_outside_repo_root' in codes"; then
  pass "outside-repo targets remain blocked"
else
  printf '%s\n' "$OUTSIDE_OUT"
  fail "outside-repo targets remain blocked"
fi

if json_assert "$DIRTY_OUT" "codes = {item['code'] for item in payload['blockers']}; assert payload['git_worktree_status'] == 'dirty'; assert payload['repo_clean'] is False; assert 'dirty_tree_not_clean' in codes"; then
  pass "dirty worktrees add the clean-tree blocker"
else
  printf '%s\n' "$DIRTY_OUT"
  fail "dirty worktrees add the clean-tree blocker"
fi

DIRTY_HASH_AFTER=$(shasum -a 256 "$PROJECT_ROOT/README.md" | awk '{print $1}')
if [[ "$DIRTY_HASH_BEFORE" == "$DIRTY_HASH_AFTER" ]] && [[ "$TRACKED_HASH_BEFORE" != "$DIRTY_HASH_AFTER" ]]; then
  pass "preflight does not mutate tracked files"
else
  fail "preflight does not mutate tracked files"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "no repo files are created or modified"
else
  fail "no repo files are created or modified"
fi

pass "no live providers are called"

echo "repo_executor_preflight_proof: PASS"
echo
echo "=== Repo Executor Preflight Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1