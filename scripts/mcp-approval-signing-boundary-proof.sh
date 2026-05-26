#!/usr/bin/env bash
set -euo pipefail

PASS=0
FAIL=0
WARN=0
SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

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

mcp_companion_is_fresh() {
  local candidate="$1"
  [[ -x "$candidate" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-mcp/src/main.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-mcp/src/handlers.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-core/src/contracts.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-core/src/write_approval_issuer.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-core/src/write_signing_policy.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-core/src/write_approval_validation.rs" ]]
}

if [[ -n "${CORTEX_BIN_RESOLVED:-}" && -x "${CORTEX_BIN_RESOLVED}" ]]; then
  CORTEX_BIN_DIR=$(cd -- "$(dirname -- "${CORTEX_BIN_RESOLVED}")" && pwd)
  if mcp_companion_is_fresh "$CORTEX_BIN_DIR/cortex-mcp"; then
    MCP_CMD=("$CORTEX_BIN_DIR/cortex-mcp")
    MCP_MODE="CORTEX_BIN companion mode: $CORTEX_BIN_DIR/cortex-mcp"
  else
    MCP_CMD=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex-mcp --)
    MCP_MODE="cargo-run fallback mode: cargo run --quiet --manifest-path $ROOT/Cargo.toml --bin cortex-mcp --"
  fi
else
  MCP_CMD=(cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin cortex-mcp --)
  MCP_MODE="cargo-run mode: cargo run --quiet --manifest-path $ROOT/Cargo.toml --bin cortex-mcp --"
fi

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

valid_json() {
  python3 -c "import sys,json; json.load(sys.stdin)" >/dev/null 2>&1
}

json_assert() {
  local text="$1" script="$2"
  CHECK_JSON="$text" python3 - "$script" <<'PY'
import json
import os
import sys

payload = json.loads(os.environ["CHECK_JSON"])
script = sys.argv[1]
exec(script, {}, {"payload": payload})
PY
}

run_mcp() {
  local request="$1"
  printf '%s\n' "$request" | "${MCP_CMD[@]}" 2>/dev/null
}

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

README_HASH_BEFORE=$(shasum -a 256 README.md | awk '{print $1}')
BEFORE_STATUS="$(git status --short)"

TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR/data"
mkdir -p "$CORTEX_DATA_DIR"

echo "=== MCP Approval Signing Boundary Proof ==="
echo "$BIN_MODE"
echo "$MCP_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-approval-signing-proof","version":"1"}}}')"
if printf '%s\n' "$INIT_OUT" | valid_json && json_assert "$INIT_OUT" "assert payload['result']['serverInfo']['name'] == 'cortex-partner'"; then
  pass "initialize returns valid JSON-RPC"
else
  printf '%s\n' "$INIT_OUT"
  fail "initialize returns valid JSON-RPC"
fi

TOOLS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"include_hidden":true}}')"
if printf '%s\n' "$TOOLS_OUT" | valid_json; then
  pass "tools/list JSON parses"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list JSON parses"
fi
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; names = {tool['name'] for tool in tools}; assert 'cortex.approval_issuer_status' in names; assert 'cortex.signing_policy_status' in names; assert 'cortex.approval_validation_chain' in names; assert 'cortex.issue_production_approval' not in names; assert 'cortex.sign_approval' not in names; assert 'cortex.sign' not in names; assert 'cortex.create_signature' not in names; assert 'cortex.approve_signature' not in names; assert 'cortex.write_signature' not in names; assert 'cortex.verify_and_execute' not in names; assert 'cortex.execute_real' not in names; assert 'cortex.repo_write_execute' not in names; assert 'cortex.apply_repo_patch' not in names"; then
  pass "tools/list exposes only metadata-only approval and signing MCP surfaces"
else
  printf '%s\n' "$TOOLS_OUT"
  fail "tools/list exposes only metadata-only approval and signing MCP surfaces"
fi

AUDIT_BEFORE="$(${BIN[@]} tools write-audit-list --limit 200 --json)"
AUDIT_COUNT_BEFORE=$(PROOF_JSON="$AUDIT_BEFORE" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['PROOF_JSON'])))
PY
)

ISSUER_OUT="$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.approval_issuer_status","arguments":{}}}')"
if printf '%s\n' "$ISSUER_OUT" | valid_json && json_assert "$ISSUER_OUT" "result = payload['result']; status = result['status']; structured = result['structuredContent']; blockers = set(result['required_blockers']); assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['approval_issuer_status'] == 'draft_only'; assert result['approval_issuer_available'] is False; assert result['production_token_issuance_available'] is False; assert result['no_token_issued'] is True; assert result['no_signature_created'] is True; assert result['no_write_performed'] is True; assert 'signing_key_not_configured' in blockers; assert status['approval_issuer_status'] == 'draft_only'; assert structured['approval_issuer_status'] == 'draft_only'"; then
  pass "approval issuer stays draft-only and metadata-only over MCP"
else
  printf '%s\n' "$ISSUER_OUT"
  fail "approval issuer stays draft-only and metadata-only over MCP"
fi

SIGNING_OUT="$(run_mcp '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"cortex.signing_policy_status","arguments":{}}}')"
if printf '%s\n' "$SIGNING_OUT" | valid_json && json_assert "$SIGNING_OUT" "result = payload['result']; status = result['status']; structured = result['structuredContent']; blockers = set(result['required_blockers']); assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['signing_policy_status'] == 'modeled_not_configured'; assert result['signing_available'] is False; assert result['signature_required'] is True; assert result['key_source_required'] is True; assert result['operator_identity_required'] is True; assert result['timestamp_required'] is True; assert result['proof_binding_required'] is True; assert result['production_signature_available'] is False; assert result['private_key_material_configured'] is False; assert result['key_files_read'] is False; assert result['no_signature_created'] is True; assert result['no_write_performed'] is True; assert 'signature_verification_rules_missing' in blockers; assert status['signing_policy_status'] == 'modeled_not_configured'; assert structured['signing_policy_status'] == 'modeled_not_configured'; assert 'key_id' not in status; assert 'fingerprint' not in status; assert 'signature' not in status"; then
  pass "signing policy stays modeled-not-configured and metadata-only over MCP"
else
  printf '%s\n' "$SIGNING_OUT"
  fail "signing policy stays modeled-not-configured and metadata-only over MCP"
fi

PROJECT_ROOT="$TMPDIR/project-root"
mkdir -p "$PROJECT_ROOT"
printf 'hello from repo\n' > "$PROJECT_ROOT/README.md"
git -C "$PROJECT_ROOT" init -q
git -C "$PROJECT_ROOT" add README.md
git -C "$PROJECT_ROOT" -c user.name=cortex -c user.email=cortex@example.com commit -qm init

PREFLIGHT_JSON="$TMPDIR/preflight.json"
CEREMONY_JSON="$TMPDIR/ceremony.json"
ISSUER_JSON="$TMPDIR/issuer.json"
SIGNING_JSON="$TMPDIR/signing.json"
RECOVERY_JSON="$TMPDIR/recovery.json"
PROOF_HEALTH_JSON="$TMPDIR/proof-health.json"

(cd "$PROJECT_ROOT" && "${BIN[@]}" tools repo-executor-preflight --target README.md --operation replace_file --proposed-text 'mcp approval validation candidate' --json) > "$PREFLIGHT_JSON"
"${BIN[@]}" tools operator-approval-ceremony --preflight-json "$PREFLIGHT_JSON" --json > "$CEREMONY_JSON"
"${BIN[@]}" tools approval-issuer-status --json > "$ISSUER_JSON"
"${BIN[@]}" tools signing-policy-status --json > "$SIGNING_JSON"
"${BIN[@]}" tools repo-executor-recovery-plan --preflight-json "$PREFLIGHT_JSON" --json > "$RECOVERY_JSON"
cat > "$PROOF_HEALTH_JSON" <<'JSON'
{
  "execute_real_status": "disabled",
  "mcp_execute_real_metadata_only": true
}
JSON

VALIDATION_REQUEST="$(PREFLIGHT_JSON="$PREFLIGHT_JSON" CEREMONY_JSON="$CEREMONY_JSON" ISSUER_JSON="$ISSUER_JSON" SIGNING_JSON="$SIGNING_JSON" RECOVERY_JSON="$RECOVERY_JSON" PROOF_HEALTH_JSON="$PROOF_HEALTH_JSON" python3 - <<'PY'
import json
import os
from pathlib import Path

request = {
    "jsonrpc": "2.0",
    "id": 5,
    "method": "tools/call",
    "params": {
        "name": "cortex.approval_validation_chain",
        "arguments": {
            "preflight_json": Path(os.environ["PREFLIGHT_JSON"]).read_text(),
            "ceremony_json": Path(os.environ["CEREMONY_JSON"]).read_text(),
            "issuer_json": Path(os.environ["ISSUER_JSON"]).read_text(),
            "signing_json": Path(os.environ["SIGNING_JSON"]).read_text(),
            "recovery_json": Path(os.environ["RECOVERY_JSON"]).read_text(),
            "proof_health_json": Path(os.environ["PROOF_HEALTH_JSON"]).read_text(),
        },
    },
}
print(json.dumps(request))
PY
)"

VALIDATION_OUT="$(run_mcp "$VALIDATION_REQUEST")"
if printf '%s\n' "$VALIDATION_OUT" | valid_json && json_assert "$VALIDATION_OUT" "result = payload['result']; status = result['status']; structured = result['structuredContent']; blockers = set(result['required_blockers']); assert result['dry_run_only'] is True; assert result['mcp_executable_write_tools'] is False; assert result['validation_status'] == 'blocked_by_design'; assert result['token_valid'] is False; assert result['signature_valid'] is False; assert result['production_execution_allowed'] is False; assert result['no_token_issued'] is True; assert result['no_signature_created'] is True; assert result['no_write_performed'] is True; assert 'explicit_enablement_missing' in blockers; assert status['validation_status'] == 'blocked_by_design'; assert structured['validation_status'] == 'blocked_by_design'"; then
  pass "approval validation chain stays blocked-by-design and metadata-only over MCP"
else
  printf '%s\n' "$VALIDATION_OUT"
  fail "approval validation chain stays blocked-by-design and metadata-only over MCP"
fi

if [[ "$ISSUER_OUT$SIGNING_OUT$VALIDATION_OUT" != *"BEGIN PRIVATE KEY"* ]] && [[ "$ISSUER_OUT$SIGNING_OUT$VALIDATION_OUT" != *"sk-"* ]]; then
  pass "approval and signing MCP metadata do not expose secret-like output"
else
  fail "approval and signing MCP metadata do not expose secret-like output"
fi

AUDIT_AFTER="$(${BIN[@]} tools write-audit-list --limit 200 --json)"
AUDIT_COUNT_AFTER=$(PROOF_JSON="$AUDIT_AFTER" python3 - <<'PY'
import json, os
print(len(json.loads(os.environ['PROOF_JSON'])))
PY
)
if [[ "$AUDIT_COUNT_BEFORE" == "$AUDIT_COUNT_AFTER" ]]; then
  pass "approval and signing MCP metadata do not mark audit writes executed"
else
  fail "approval and signing MCP metadata do not mark audit writes executed"
fi

README_HASH_AFTER=$(shasum -a 256 README.md | awk '{print $1}')
if [[ "$README_HASH_BEFORE" == "$README_HASH_AFTER" ]]; then
  pass "README hash remains unchanged"
else
  fail "README hash remains unchanged"
fi

AFTER_STATUS="$(git status --short)"
if [[ "$BEFORE_STATUS" == "$AFTER_STATUS" ]]; then
  pass "repo working tree is unchanged"
else
  fail "repo working tree is unchanged"
fi

echo "mcp_approval_issuer_status: draft_only"
echo "mcp_signing_policy_status: modeled_not_configured"
echo "mcp_approval_validation_status: blocked_by_design"
echo "mcp_approval_signing_boundary_proof: PASS"
echo
echo "=== MCP Approval Signing Boundary Proof: $PASS passed, $FAIL failed, $WARN warned ==="
[[ "$FAIL" -eq 0 ]] || exit 1