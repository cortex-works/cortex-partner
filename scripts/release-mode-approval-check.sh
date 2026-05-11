#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

JSON_OUTPUT=false
SELF_TEST=false
DRY_RUN_RELEASE_MODE=false
UNKNOWN_OPTION=""

for arg in "$@"; do
  if [[ "$arg" == "--json" ]]; then
    JSON_OUTPUT=true
    break
  fi
done

while [[ $# -gt 0 ]]; do
  case "$1" in
    --json) JSON_OUTPUT=true; shift ;;
    --self-test) SELF_TEST=true; shift ;;
    --dry-run-release-mode) DRY_RUN_RELEASE_MODE=true; shift ;;
    *) UNKNOWN_OPTION="$1"; break ;;
  esac
done

if [[ -n "$UNKNOWN_OPTION" ]]; then
  if [[ "$JSON_OUTPUT" == "true" ]]; then
    cat <<JSON
{
  "status": "error",
  "reason": "unknown option: $UNKNOWN_OPTION",
  "release_mode_approved": false,
  "strict_proof_allowed": false,
  "artifact_generation_allowed": false,
  "tag_allowed": false,
  "publish_allowed": false,
  "provider_calls_made": false,
  "exit_code": 2
}
JSON
  else
    echo "ERROR: unknown option: $UNKNOWN_OPTION"
  fi
  exit 2
fi

release_mode_approved="${CORTEX_RELEASE_MODE_APPROVED:-false}"
strict_proof_approved="${CORTEX_STRICT_PROOF_APPROVED:-false}"
artifacts_approved="${CORTEX_RELEASE_ARTIFACTS_APPROVED:-false}"
tag_approved="${CORTEX_TAG_APPROVED:-false}"
publish_approved="${CORTEX_PUBLISH_APPROVED:-false}"

status="blocked"
if [[ "$DRY_RUN_RELEASE_MODE" == "true" ]]; then
  if [[ "$release_mode_approved" == "true" ]] && [[ "$strict_proof_approved" == "true" ]] && [[ "$artifacts_approved" == "true" ]] && [[ "$tag_approved" == "false" ]] && [[ "$publish_approved" == "false" ]]; then
    status="dry_run_approved"
  fi
elif [[ "$release_mode_approved" == "true" ]] && [[ "$strict_proof_approved" == "true" ]] && [[ "$artifacts_approved" == "true" ]] && [[ "$tag_approved" == "true" ]] && [[ "$publish_approved" == "true" ]]; then
  status="approved"
fi

print_json() {
  local strict_allowed=$strict_proof_approved
  local release_artifacts_allowed=$artifacts_approved
  local tag_out=false
  local publish_out=false
  if [[ "$status" == "dry_run_approved" ]]; then
    strict_allowed=true
    release_artifacts_allowed=true
  elif [[ "$status" == "approved" ]]; then
    strict_allowed=true
    release_artifacts_allowed=true
    tag_out=true
    publish_out=true
  fi
  cat <<JSON
{
  "status": "$status",
  "dry_run_release_mode": $DRY_RUN_RELEASE_MODE,
  "release_mode_approved": $release_mode_approved,
  "strict_proof_allowed": $strict_allowed,
  "release_artifacts_allowed": $release_artifacts_allowed,
  "artifact_generation_allowed": $release_artifacts_allowed,
  "tag_allowed": $tag_out,
  "publish_allowed": $publish_out,
  "live_provider_allowed": false,
  "actions_performed": [],
  "no_tag_touched": true,
  "no_publish_performed": true,
  "provider_calls_made": false,
  "exit_code": 0
}
JSON
}

print_text() {
  echo "=== Release Mode Approval Check ==="
  echo "status=$status"
  echo "release_mode_approved=$release_mode_approved"
  echo "strict_proof_allowed=$strict_proof_approved"
  echo "artifact_generation_allowed=$artifacts_approved"
  echo "tag_allowed=$tag_approved"
  echo "publish_allowed=$publish_approved"
  echo "actions_executed=false"
  echo "provider_calls_made=false"
  if [[ "$status" == "approved" ]]; then
    echo "Approval env validation passed. No strict proof, artifact generation, tag, publish, or provider-call actions were executed."
  else
    echo "Release mode remains blocked. No strict proof, artifact generation, tag, publish, or provider-call actions were executed."
  fi
}

run_self_test() {
  local pass=0
  local fail=0
  local before_status after_status before_tags after_tags
  local default_json partial_json full_json

  before_status=$(git status --short)
  before_tags=$(git tag --list | sort)

  echo "=== Release Mode Approval Check Self-Test ==="

  default_json=$("$0" --json)
  if echo "$default_json" | rg -q '"status": "blocked"' && \
     echo "$default_json" | rg -q '"release_mode_approved": false' && \
     echo "$default_json" | rg -q '"strict_proof_allowed": false' && \
     echo "$default_json" | rg -q '"artifact_generation_allowed": false' && \
     echo "$default_json" | rg -q '"tag_allowed": false' && \
     echo "$default_json" | rg -q '"publish_allowed": false'; then
    echo "  PASS: default state is blocked with all approvals false"
    pass=$((pass + 1))
  else
    echo "  FAIL: default state is blocked with all approvals false"
    fail=$((fail + 1))
  fi

  partial_json=$(CORTEX_RELEASE_MODE_APPROVED=true "$0" --json)
  if echo "$partial_json" | rg -q '"status": "blocked"'; then
    echo "  PASS: partial approvals remain blocked"
    pass=$((pass + 1))
  else
    echo "  FAIL: partial approvals remain blocked"
    fail=$((fail + 1))
  fi

  full_json=$(CORTEX_RELEASE_MODE_APPROVED=true CORTEX_STRICT_PROOF_APPROVED=true CORTEX_RELEASE_ARTIFACTS_APPROVED=true CORTEX_TAG_APPROVED=true CORTEX_PUBLISH_APPROVED=true "$0" --json)
  if echo "$full_json" | rg -q '"status": "approved"'; then
    echo "  PASS: full approvals report approved"
    pass=$((pass + 1))
  else
    echo "  FAIL: full approvals report approved"
    fail=$((fail + 1))
  fi

  dry_run_json=$(CORTEX_RELEASE_MODE_APPROVED=true CORTEX_STRICT_PROOF_APPROVED=true CORTEX_RELEASE_ARTIFACTS_APPROVED=true CORTEX_TAG_APPROVED=false CORTEX_PUBLISH_APPROVED=false "$0" --dry-run-release-mode --json)
  if echo "$dry_run_json" | rg -q '"status": "dry_run_approved"' && \
     echo "$dry_run_json" | rg -q '"dry_run_release_mode": true' && \
     echo "$dry_run_json" | rg -q '"strict_proof_allowed": true' && \
     echo "$dry_run_json" | rg -q '"release_artifacts_allowed": true' && \
     echo "$dry_run_json" | rg -q '"tag_allowed": false' && \
     echo "$dry_run_json" | rg -q '"publish_allowed": false' && \
     echo "$dry_run_json" | rg -q '"no_tag_touched": true' && \
     echo "$dry_run_json" | rg -q '"no_publish_performed": true'; then
    echo "  PASS: dry-run mode allows strict proof/artifacts but blocks tag/publish"
    pass=$((pass + 1))
  else
    echo "  FAIL: dry-run mode allows strict proof/artifacts but blocks tag/publish"
    fail=$((fail + 1))
  fi

  dry_run_partial_json=$(CORTEX_RELEASE_MODE_APPROVED=true CORTEX_STRICT_PROOF_APPROVED=false CORTEX_RELEASE_ARTIFACTS_APPROVED=false CORTEX_TAG_APPROVED=false CORTEX_PUBLISH_APPROVED=false "$0" --dry-run-release-mode --json)
  if echo "$dry_run_partial_json" | rg -q '"status": "blocked"'; then
    echo "  PASS: dry-run partial approvals remain blocked"
    pass=$((pass + 1))
  else
    echo "  FAIL: dry-run partial approvals remain blocked"
    fail=$((fail + 1))
  fi

  after_status=$(git status --short)
  after_tags=$(git tag --list | sort)

  if [[ "$before_status" == "$after_status" ]]; then
    echo "  PASS: self-test generated no files"
    pass=$((pass + 1))
  else
    echo "  FAIL: self-test generated no files"
    fail=$((fail + 1))
  fi

  if [[ "$before_tags" == "$after_tags" ]]; then
    echo "  PASS: self-test touched no tags"
    pass=$((pass + 1))
  else
    echo "  FAIL: self-test touched no tags"
    fail=$((fail + 1))
  fi

  echo ""
  echo "=== Self-Test: $pass passed, $fail failed ==="
  if [[ "$fail" -eq 0 ]]; then
    echo "release_mode_approval_check: SELF-TEST PASS"
    exit 0
  fi
  echo "release_mode_approval_check: SELF-TEST FAIL"
  exit 1
}

if [[ "$SELF_TEST" == "true" ]]; then
  run_self_test
fi

if [[ "$JSON_OUTPUT" == "true" ]]; then
  print_json
else
  print_text
fi

exit 0
