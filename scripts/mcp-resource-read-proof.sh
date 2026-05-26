#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0
ALL_OUTPUTS=""

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { echo "  WARN: $1"; WARN=$((WARN + 1)); }

valid_json() {
  python3 -c "import sys,json; json.load(sys.stdin)" >/dev/null 2>&1
}

json_assert() {
  local text="$1"
  local script="$2"
  PROOF_JSON="$text" python3 - "$script" <<'PY'
import json
import os
import sys

payload = json.loads(os.environ["PROOF_JSON"])
script = sys.argv[1]
exec(script, {}, {"payload": payload})
PY
}

extract_resource_uri() {
  local text="$1"
  PROOF_JSON="$text" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ["PROOF_JSON"])
for item in payload.get("result", {}).get("content", []):
    if item.get("type") == "resource_link":
        print(item.get("uri", ""))
        break
PY
}

snapshot_release_artifacts() {
  find "$ROOT" -maxdepth 1 -type f \( -name '*source.zip' -o -name '*review-artifacts*.zip' \) -print | sort
}

record_output() {
  ALL_OUTPUTS+="$1"
  ALL_OUTPUTS+=$'\n'
}

mcp_companion_is_fresh() {
  local candidate="$1"
  [[ -x "$candidate" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-mcp/src/main.rs" ]] || return 1
  [[ "$candidate" -nt "$ROOT/cortex-mcp/src/handlers.rs" ]]
}

if [[ -n "${CORTEX_BIN:-}" && -x "${CORTEX_BIN}" ]]; then
  CORTEX_BIN_DIR=$(cd -- "$(dirname -- "${CORTEX_BIN}")" && pwd)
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

run_mcp() {
  printf '%s\n' "$1" | "${MCP_CMD[@]}" 2>/dev/null
}

SECRET_RE='SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}'
PRIVATE_KEY_RE='BEGIN [A-Z ]*PRI''VATE KEY'

unset CORTEX_ENABLE_REAL_PROVIDERS
unset CORTEX_ENABLE_REAL_EXECUTION
unset CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD
unset CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD
unset CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF
unset CORTEX_RELEASE_MODE

TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR/data"
mkdir -p "$CORTEX_DATA_DIR"
export CORTEX_MCP_PROVIDER_MODE=mock
export CORTEX_PROVIDER_MODE=mock

BEFORE_RELEASE_ARTIFACTS="$(snapshot_release_artifacts)"

echo "=== MCP Resource Read Proof ==="
echo "$MCP_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

echo "--- initialize ---"
INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-resource-proof","version":"1"}}}')"
record_output "$INIT_OUT"
if printf '%s\n' "$INIT_OUT" | valid_json; then
  pass "initialize JSON parses"
else
  fail "initialize JSON parses"
fi
if json_assert "$INIT_OUT" "assert payload['result']['serverInfo']['name'] == 'cortex-partner'; assert 'resources' in payload['result']['capabilities']"; then
  pass "initialize advertises resources"
else
  fail "initialize advertises resources"
fi
if json_assert "$INIT_OUT" "caps = payload['result']['capabilities']; assert 'resources' in caps; assert 'tools' in caps; assert 'resourceTemplates' not in caps"; then
  pass "initialize capability shape is spec-aligned"
  echo "initialize_capabilities_checked: PASS"
else
  fail "initialize capability shape is spec-aligned"
fi

echo "--- resources/templates/list ---"
TEMPLATES_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"resources/templates/list","params":{}}')"
record_output "$TEMPLATES_OUT"
if printf '%s
' "$TEMPLATES_OUT" | valid_json; then
  pass "resources/templates/list JSON parses"
else
  fail "resources/templates/list JSON parses"
fi
if json_assert "$TEMPLATES_OUT" "assert 'resourceTemplates' in payload['result']; assert isinstance(payload['result']['resourceTemplates'], list); assert len(payload['result']['resourceTemplates']) >= 4"; then
  pass "resources/templates/list returns resourceTemplates array"
else
  fail "resources/templates/list returns resourceTemplates array"
fi
if PROOF_JSON="$TEMPLATES_OUT" python3 - <<'PY'
import json
import os

payload = json.loads(os.environ["PROOF_JSON"])
templates = payload.get("result", {}).get("resourceTemplates", [])
required_uris = [
    "cortex://compact/tool-result/{invocation_id}",
    "cortex://project/file-preview/{path}",
    "cortex://project/dir-list/{path}",
    "cortex://project/search/{query}",
]
found_uris = {t.get("uriTemplate") for t in templates}
for uri in required_uris:
    assert uri in found_uris, f"missing template: {uri}"
for t in templates:
    assert t.get("uriTemplate"), "template missing uriTemplate"
    assert t.get("name"), f"{t.get('uriTemplate')}: missing name"
    assert t.get("description"), f"{t.get('uriTemplate')}: missing description"
    assert t.get("mimeType") == "application/json", f"{t.get('uriTemplate')}: mimeType must be application/json"
PY
then
  pass "resources/templates/list templates have required fields"
  echo "resource_templates_discovered_by_method: PASS"
else
  fail "resources/templates/list templates have required fields"
fi

echo "--- tools/list ---"
TOOLS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')"
record_output "$TOOLS_OUT"
if printf '%s\n' "$TOOLS_OUT" | valid_json; then
  pass "tools/list JSON parses"
else
  fail "tools/list JSON parses"
fi
if json_assert "$TOOLS_OUT" "tools = payload['result']['tools']; dynamic = {tool['name']: tool for tool in tools}; assert 'project.files.read' in dynamic; assert 'project.search_text' in dynamic; assert dynamic['project.files.read']['outputSchema']['type'] == 'object'; assert 'summary' in dynamic['project.files.read']['outputSchema']['required']"; then
  pass "tools/list advertises outputSchema"
else
  fail "tools/list advertises outputSchema"
fi

echo "--- tools/call project.files.read ---"
FILE_CALL_OUT="$(run_mcp '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"project.files.read","arguments":{"path":"README.md"}}}')"
record_output "$FILE_CALL_OUT"
if printf '%s\n' "$FILE_CALL_OUT" | valid_json; then
  pass "project.files.read call JSON parses"
else
  fail "project.files.read call JSON parses"
fi
if json_assert "$FILE_CALL_OUT" "result = payload['result']; assert result['structuredContent'] == result['compact_result']; assert any(item.get('type') == 'resource_link' for item in result['content']); assert any(item.get('type') == 'text' and 'Previewed' in item.get('text', '') for item in result['content']); assert result['compact_result']['kind'] == 'file_preview'; assert result['compact_ref']['readable'] is True"; then
  pass "project.files.read exposes backed resource link"
else
  fail "project.files.read exposes backed resource link"
fi

FILE_URI="$(extract_resource_uri "$FILE_CALL_OUT")"
if [[ -n "$FILE_URI" ]]; then
  pass "project.files.read returned resource URI"
else
  fail "project.files.read returned resource URI"
fi

echo "--- resources/read project.files.read URI ---"
FILE_READ_OUT="$(run_mcp "$(printf '{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"resources/read\",\"params\":{\"uri\":\"%s\"}}' "$FILE_URI")")"
record_output "$FILE_READ_OUT"
if printf '%s\n' "$FILE_READ_OUT" | valid_json; then
  pass "resources/read file URI JSON parses"
else
  fail "resources/read file URI JSON parses"
fi
if RESOURCE_URI="$FILE_URI" PROOF_JSON="$FILE_READ_OUT" python3 - <<'PY'
import json
import os
import re

payload = json.loads(os.environ["PROOF_JSON"])
result = payload["result"]
contents = result["contents"]
assert len(contents) == 1
item = contents[0]
assert item["uri"] == os.environ["RESOURCE_URI"]
assert item["mimeType"] == "application/json"
assert item["size"] > 0
assert len(item["text"]) < 20000
parsed = json.loads(item["text"])
assert parsed["compact_result"]["kind"] == "file_preview"
assert parsed["compact_result"]["resource_uri"] == os.environ["RESOURCE_URI"]
mode = parsed["compact_result"].get("resource_mode")
assert mode in ("live", "snapshot")
source_bytes = int(parsed["compact_result"].get("source_byte_count", 0) or 0)
response_bytes = int(parsed["compact_result"].get("response_byte_count", 0) or 0)
assert source_bytes > 0 and response_bytes > 0
assert source_bytes >= response_bytes
assert re.search(r"SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}", item["text"], re.I) is None
private_key_re = r"BEGIN [A-Z ]*PRI" + r"VATE KEY"
assert re.search(private_key_re, item["text"], re.I) is None
PY
then
  pass "resources/read file URI succeeds and is bounded"
else
  fail "resources/read file URI succeeds and is bounded"
fi

echo "--- tools/call project.search_text ---"
SEARCH_CALL_OUT="$(run_mcp '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"project.search_text","arguments":{"query":"compact"}}}')"
record_output "$SEARCH_CALL_OUT"
if printf '%s\n' "$SEARCH_CALL_OUT" | valid_json; then
  pass "project.search_text call JSON parses"
else
  fail "project.search_text call JSON parses"
fi
if json_assert "$SEARCH_CALL_OUT" "result = payload['result']; assert result['structuredContent'] == result['compact_result']; assert result['compact_result']['kind'] == 'search_hits'; assert result['compact_ref']['readable'] is True; assert any(item.get('type') == 'resource_link' for item in result['content'])"; then
  pass "project.search_text exposes backed resource link"
else
  fail "project.search_text exposes backed resource link"
fi

SEARCH_URI="$(extract_resource_uri "$SEARCH_CALL_OUT")"
if [[ -n "$SEARCH_URI" ]]; then
  pass "project.search_text returned resource URI"
else
  fail "project.search_text returned resource URI"
fi

echo "--- resources/read project.search_text URI ---"
SEARCH_READ_OUT="$(run_mcp "$(printf '{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"resources/read\",\"params\":{\"uri\":\"%s\"}}' "$SEARCH_URI")")"
record_output "$SEARCH_READ_OUT"
if printf '%s\n' "$SEARCH_READ_OUT" | valid_json; then
  pass "resources/read search URI JSON parses"
else
  fail "resources/read search URI JSON parses"
fi
if RESOURCE_URI="$SEARCH_URI" PROOF_JSON="$SEARCH_READ_OUT" python3 - <<'PY'
import json
import os
import re

payload = json.loads(os.environ["PROOF_JSON"])
item = payload["result"]["contents"][0]
assert item["uri"] == os.environ["RESOURCE_URI"]
assert item["mimeType"] == "application/json"
assert len(item["text"]) < 20000
parsed = json.loads(item["text"])
assert parsed["compact_result"]["kind"] == "search_hits"
assert parsed["compact_result"]["resource_uri"] == os.environ["RESOURCE_URI"]
mode = parsed["compact_result"].get("resource_mode")
assert mode in ("live", "snapshot")
source_bytes = int(parsed["compact_result"].get("source_byte_count", 0) or 0)
response_bytes = int(parsed["compact_result"].get("response_byte_count", 0) or 0)
assert source_bytes > 0 and response_bytes > 0
assert source_bytes >= response_bytes
assert re.search(r"SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}", item["text"], re.I) is None
private_key_re = r"BEGIN [A-Z ]*PRI" + r"VATE KEY"
assert re.search(private_key_re, item["text"], re.I) is None
PY
then
  pass "resources/read search URI succeeds and is bounded"
else
  fail "resources/read search URI succeeds and is bounded"
fi

echo "--- resources/read denied URIs ---"
DENIED_CALL_OUT="$(run_mcp '{"jsonrpc":"2.0","id":70,"method":"tools/call","params":{"name":"project.files.read","arguments":{"path":".env"}}}')"
record_output "$DENIED_CALL_OUT"
if printf '%s\n' "$DENIED_CALL_OUT" | valid_json; then
  pass "tools/call denied env JSON parses"
else
  fail "tools/call denied env JSON parses"
fi
if json_assert "$DENIED_CALL_OUT" "result = payload.get('result', {}); compact_ref = result.get('compact_ref', {}); assert compact_ref.get('readable') is False; assert compact_ref.get('snapshot_uri') in (None, '')"; then
  pass "tools/call denied env emits no snapshot URI"
else
  fail "tools/call denied env emits no snapshot URI"
fi

DENIED_ENV_OUT="$(run_mcp '{"jsonrpc":"2.0","id":7,"method":"resources/read","params":{"uri":"cortex://project/file-preview/.env"}}')"
record_output "$DENIED_ENV_OUT"
if printf '%s\n' "$DENIED_ENV_OUT" | valid_json; then
  pass "resources/read denied env JSON parses"
else
  fail "resources/read denied env JSON parses"
fi
if json_assert "$DENIED_ENV_OUT" "assert payload['error']['message'].lower().find('denied') >= 0"; then
  pass "resources/read denies .env"
else
  fail "resources/read denies .env"
fi

DENIED_TRAVERSAL_OUT="$(run_mcp '{"jsonrpc":"2.0","id":8,"method":"resources/read","params":{"uri":"cortex://project/file-preview/..%2FREADME.md"}}')"
record_output "$DENIED_TRAVERSAL_OUT"
if printf '%s\n' "$DENIED_TRAVERSAL_OUT" | valid_json; then
  pass "resources/read denied traversal JSON parses"
else
  fail "resources/read denied traversal JSON parses"
fi
if json_assert "$DENIED_TRAVERSAL_OUT" "assert payload['error']['message'].lower().find('denied') >= 0"; then
  pass "resources/read denies path traversal"
else
  fail "resources/read denies path traversal"
fi

UNKNOWN_SNAPSHOT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":71,"method":"resources/read","params":{"uri":"cortex://compact/tool-result/snapshot-does-not-exist"}}')"
record_output "$UNKNOWN_SNAPSHOT_OUT"
if printf '%s\n' "$UNKNOWN_SNAPSHOT_OUT" | valid_json; then
  pass "unknown snapshot read JSON parses"
else
  fail "unknown snapshot read JSON parses"
fi
if json_assert "$UNKNOWN_SNAPSHOT_OUT" "assert payload.get('error') is not None"; then
  pass "unknown snapshot read returns error"
else
  fail "unknown snapshot read returns error"
fi

echo "--- Snapshot Size Policy Validation ---"

# Validate snapshot policy deterministically from named resource/read payloads.
# Parse failures are hard errors; no silent skip on malformed JSON.
validate_snapshot_policy() {
  local label="$1"
  local payload_json="$2"
  PROOF_JSON="$payload_json" LABEL="$label" python3 - <<'PYEOF'
import json
import os
import sys

def get_policy(kind):
    if kind in ("file_preview", "search_hits", "directory_listing"):
        return "large_source_bounded"
    elif kind in ("git_status", "git_diff_summary", "provider_health"):
        return "metadata_allowed"
    return "unknown"

label = os.environ["LABEL"]
try:
    payload = json.loads(os.environ["PROOF_JSON"])
except json.JSONDecodeError as e:
    print(f"snapshot_size_policy_checked: FAIL - {label}: JSON parse error: {e}")
    sys.exit(1)

result = payload.get("result") or {}
contents = result.get("contents") or []
if not contents:
    print(f"snapshot_size_policy_checked: FAIL - {label}: no contents in result")
    sys.exit(1)

item = contents[0]
if item.get("mimeType") != "application/json":
    print(f"snapshot_size_policy_checked: FAIL - {label}: mimeType is not application/json")
    sys.exit(1)

try:
    parsed = json.loads(item.get("text", ""))
except json.JSONDecodeError as e:
    print(f"snapshot_size_policy_checked: FAIL - {label}: inner text is not JSON: {e}")
    sys.exit(1)

compact = parsed.get("compact_result") or {}
if parsed.get("read_mode") != "snapshot":
    print(f"snapshot_size_policy_checked: FAIL - {label}: read_mode={parsed.get('read_mode')}, expected 'snapshot'")
    sys.exit(1)
if not str(parsed.get("read_stability_note", "")).strip():
    print(f"snapshot_size_policy_checked: FAIL - {label}: missing read_stability_note")
    sys.exit(1)
if int(parsed.get("compact_json_bytes", 0) or 0) <= 0:
    print(f"snapshot_size_policy_checked: FAIL - {label}: compact_json_bytes must be > 0")
    sys.exit(1)
if not str(parsed.get("snapshot_uri", "")).startswith("cortex://compact/"):
    print(f"snapshot_size_policy_checked: FAIL - {label}: snapshot_uri is missing or invalid")
    sys.exit(1)
resource_mode = compact.get("resource_mode", "unknown")
kind = compact.get("kind", "unknown")
source_bytes = int(compact.get("source_byte_count", 0) or 0)
response_bytes = int(compact.get("response_byte_count", 0) or 0)

if resource_mode != "snapshot":
    print(f"snapshot_size_policy_checked: FAIL - {label}: resource_mode={resource_mode}, expected 'snapshot'")
    sys.exit(1)

if response_bytes <= 0:
    print(f"snapshot_size_policy_checked: FAIL - {label}: response_byte_count={response_bytes} must be > 0")
    sys.exit(1)

if source_bytes < 0:
    print(f"snapshot_size_policy_checked: FAIL - {label}: source_byte_count={source_bytes} must be >= 0")
    sys.exit(1)

policy = get_policy(kind)
if policy == "unknown":
    print(f"snapshot_size_policy_checked: FAIL - {label}: unknown resource kind: {kind}")
    sys.exit(1)

if policy == "large_source_bounded" and source_bytes >= 1024:
    if response_bytes > source_bytes:
        print(f"snapshot_size_policy_checked: FAIL - {label}: large_source_bounded violation: response={response_bytes} > source={source_bytes}")
        sys.exit(1)

print(f"snapshot_size_policy_checked: PASS ({label}: kind={kind}, policy={policy}, source={source_bytes}, response={response_bytes})")
PYEOF
}

POLICY_VALIDATED=0

# Validate file snapshot read (FILE_READ_OUT captured above)
if [[ -n "${FILE_READ_OUT:-}" ]]; then
  if validate_snapshot_policy "file_snapshot" "$FILE_READ_OUT"; then
    pass "snapshot policy: file_snapshot validated"
    POLICY_VALIDATED=$((POLICY_VALIDATED + 1))
  else
    fail "snapshot policy: file_snapshot validated"
  fi
else
  fail "snapshot policy: FILE_READ_OUT missing"
fi

# Validate search snapshot read (SEARCH_READ_OUT captured above)
if [[ -n "${SEARCH_READ_OUT:-}" ]]; then
  if validate_snapshot_policy "search_snapshot" "$SEARCH_READ_OUT"; then
    pass "snapshot policy: search_snapshot validated"
    POLICY_VALIDATED=$((POLICY_VALIDATED + 1))
  else
    fail "snapshot policy: search_snapshot validated"
  fi
else
  fail "snapshot policy: SEARCH_READ_OUT missing"
fi

if [[ "$POLICY_VALIDATED" -ge 1 ]]; then
  echo "snapshot_policy_payloads_validated: $POLICY_VALIDATED"
  pass "at least 1 snapshot payload validated for policy"
else
  fail "at least 1 snapshot payload validated for policy"
fi
if printf '%s\n' "$ALL_OUTPUTS" | grep -qiE "$SECRET_RE"; then
  fail "no secrets"
else
  pass "no secrets"
fi

if printf '%s\n' "$ALL_OUTPUTS" | grep -qiE "$PRIVATE_KEY_RE"; then
  fail "no private key markers"
else
  pass "no private key markers"
fi

if [[ "$(snapshot_release_artifacts)" == "$BEFORE_RELEASE_ARTIFACTS" ]]; then
  pass "no release artifacts"
else
  fail "no release artifacts"
fi

pass "no live provider calls required"

if [[ "$FAIL" -eq 0 ]]; then
  echo "mcp_resource_read_proof: PASS"
else
  echo "mcp_resource_read_proof: FAIL"
fi

echo ""
echo "=== MCP Resource Read Proof: $PASS passed, $FAIL failed, $WARN warned ==="

[[ "$FAIL" -eq 0 ]]
