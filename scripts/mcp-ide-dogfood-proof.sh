#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

PASS=0
FAIL=0
WARN=0
ALL_OUTPUTS=""
JSON_MODE=false
QUIET=false
SNAPSHOT_SAFETY_PASSED=true

usage() {
  cat <<'EOF'
Usage: scripts/mcp-ide-dogfood-proof.sh [--json] [--quiet] [--help]

Options:
  --json   Emit exactly one JSON object to stdout (logs go to stderr)
  --quiet  Suppress human logs
  --help   Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --json)
      JSON_MODE=true
      ;;
    --quiet)
      QUIET=true
      ;;
    --help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

LOG_FD=1
if [[ "$JSON_MODE" == "true" ]]; then
  LOG_FD=2
fi

log_line() {
  if [[ "$QUIET" == "false" ]]; then
    printf '%s\n' "$1" >&"$LOG_FD"
  fi
}

pass() { log_line "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { log_line "  FAIL: $1"; FAIL=$((FAIL + 1)); }
warn() { log_line "  WARN: $1"; WARN=$((WARN + 1)); }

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

extract_compact_ref_uri() {
  local text="$1"
  local key="$2"
  PROOF_JSON="$text" python3 - "$key" <<'PY'
import json
import os
import sys

key = sys.argv[1]
payload = json.loads(os.environ["PROOF_JSON"])
value = payload.get("result", {}).get("compact_ref", {}).get(key)
if isinstance(value, str):
    print(value)
PY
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

log_line "=== MCP IDE Dogfood Proof ==="
log_line "$MCP_MODE"
log_line "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

log_line "--- initialize ---"
INIT_OUT="$(run_mcp '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-ide-dogfood","version":"1"}}}')"
record_output "$INIT_OUT"
if printf '%s\n' "$INIT_OUT" | valid_json; then pass "initialize JSON parses"; else fail "initialize JSON parses"; fi
if json_assert "$INIT_OUT" "assert payload['result']['serverInfo']['name'] == 'cortex-partner'; assert 'resources' in payload['result']['capabilities']"; then
  pass "initialize advertises resources"
else
  fail "initialize advertises resources"
fi

log_line "--- tools/list ---"
TOOLS_OUT="$(run_mcp '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}')"
record_output "$TOOLS_OUT"
if printf '%s\n' "$TOOLS_OUT" | valid_json; then pass "tools/list JSON parses"; else fail "tools/list JSON parses"; fi
if json_assert "$TOOLS_OUT" "tools = {t['name'] for t in payload['result']['tools']}; assert {'project.git.status','project.files.read','project.search_text','project.git.diff_summary'}.issubset(tools)"; then
  pass "tools/list includes read-only dogfood set"
else
  fail "tools/list includes read-only dogfood set"
fi

log_line "--- tools/call read-only set ---"
CALL_GIT_STATUS="$(run_mcp '{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"project.git.status","arguments":{}}}')"
CALL_FILES_READ="$(run_mcp '{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"project.files.read","arguments":{"path":"README.md"}}}')"
CALL_SEARCH_TEXT="$(run_mcp '{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"project.search_text","arguments":{"query":"compact"}}}')"
CALL_GIT_DIFF="$(run_mcp '{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"project.git.diff_summary","arguments":{}}}')"
record_output "$CALL_GIT_STATUS"
record_output "$CALL_FILES_READ"
record_output "$CALL_SEARCH_TEXT"
record_output "$CALL_GIT_DIFF"

for label in CALL_GIT_STATUS CALL_FILES_READ CALL_SEARCH_TEXT CALL_GIT_DIFF; do
  if printf '%s\n' "${!label}" | valid_json; then
    pass "$label JSON parses"
  else
    fail "$label JSON parses"
  fi
done

if json_assert "$CALL_FILES_READ" "result = payload['result']; assert result['compact_ref']['mode'] in ('snapshot','live'); assert result['compact_result']['kind'] == 'file_preview'; assert result['compact_ref']['readable'] is True"; then
  pass "files.read returns compact result and readable ref"
else
  fail "files.read returns compact result and readable ref"
fi
if json_assert "$CALL_SEARCH_TEXT" "result = payload['result']; assert result['compact_result']['kind'] == 'search_hits'; assert result['compact_ref']['readable'] is True"; then
  pass "search_text returns compact result and readable ref"
else
  fail "search_text returns compact result and readable ref"
fi

FILE_SNAPSHOT_URI="$(extract_compact_ref_uri "$CALL_FILES_READ" "snapshot_uri")"
FILE_LIVE_URI="$(extract_compact_ref_uri "$CALL_FILES_READ" "live_uri")"
SEARCH_SNAPSHOT_URI="$(extract_compact_ref_uri "$CALL_SEARCH_TEXT" "snapshot_uri")"

if [[ -n "$FILE_SNAPSHOT_URI" ]]; then pass "files.read exposes snapshot URI"; else fail "files.read exposes snapshot URI"; fi
if [[ -n "$FILE_LIVE_URI" ]]; then pass "files.read exposes live URI"; else fail "files.read exposes live URI"; fi
if [[ -n "$SEARCH_SNAPSHOT_URI" ]]; then pass "search_text exposes snapshot URI"; else warn "search_text exposes snapshot URI"; fi

log_line "--- resources/read snapshot + live ---"
READ_FILE_SNAPSHOT="$(run_mcp "$(printf '{\"jsonrpc\":\"2.0\",\"id\":20,\"method\":\"resources/read\",\"params\":{\"uri\":\"%s\"}}' "$FILE_SNAPSHOT_URI")")"
READ_FILE_LIVE="$(run_mcp "$(printf '{\"jsonrpc\":\"2.0\",\"id\":21,\"method\":\"resources/read\",\"params\":{\"uri\":\"%s\"}}' "$FILE_LIVE_URI")")"
READ_SEARCH_SNAPSHOT=""
if [[ -n "$SEARCH_SNAPSHOT_URI" ]]; then
  READ_SEARCH_SNAPSHOT="$(run_mcp "$(printf '{\"jsonrpc\":\"2.0\",\"id\":22,\"method\":\"resources/read\",\"params\":{\"uri\":\"%s\"}}' "$SEARCH_SNAPSHOT_URI")")"
fi
record_output "$READ_FILE_SNAPSHOT"
record_output "$READ_FILE_LIVE"
record_output "$READ_SEARCH_SNAPSHOT"

if printf '%s\n' "$READ_FILE_SNAPSHOT" | valid_json; then pass "read files snapshot JSON parses"; else fail "read files snapshot JSON parses"; fi
if printf '%s\n' "$READ_FILE_LIVE" | valid_json; then pass "read files live JSON parses"; else fail "read files live JSON parses"; fi
if [[ -n "$READ_SEARCH_SNAPSHOT" ]]; then
  if printf '%s\n' "$READ_SEARCH_SNAPSHOT" | valid_json; then pass "read search snapshot JSON parses"; else fail "read search snapshot JSON parses"; fi
fi

if json_assert "$READ_FILE_SNAPSHOT" "item = payload['result']['contents'][0]; parsed = __import__('json').loads(item['text']); assert parsed['compact_result']['resource_mode'] == 'snapshot'"; then
  pass "snapshot read reports snapshot mode"
else
  fail "snapshot read reports snapshot mode"
fi
if json_assert "$READ_FILE_LIVE" "item = payload['result']['contents'][0]; parsed = __import__('json').loads(item['text']); assert parsed['compact_result']['resource_mode'] == 'live'"; then
  pass "live read reports live mode"
else
  fail "live read reports live mode"
fi

if json_assert "$READ_FILE_SNAPSHOT" "
import re
item = payload['result']['contents'][0]
text = item['text']
assert item['mimeType'] == 'application/json'
assert len(text) < 20000
parsed = __import__('json').loads(text)
compact = parsed['compact_result']
assert compact['resource_mode'] == 'snapshot'
assert isinstance(compact.get('summary'), str) and compact['summary']
assert int(compact.get('source_byte_count', 0)) > 0
assert int(compact.get('response_byte_count', 0)) > 0
assert int(compact.get('source_byte_count', 0)) >= int(compact.get('response_byte_count', 0))
assert compact.get('preview_text') or compact.get('machine_data') is not None
assert re.search(r'SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}', text, re.I) is None
private_key_re = r'BEGIN [A-Z ]*PRI' + r'VATE KEY'
assert re.search(private_key_re, text, re.I) is None
"; then
  pass "snapshot resource payload is compact and redacted"
else
  fail "snapshot resource payload is compact and redacted"
  SNAPSHOT_SAFETY_PASSED=false
fi

CALL_DENIED_ENV="$(run_mcp '{"jsonrpc":"2.0","id":23,"method":"tools/call","params":{"name":"project.files.read","arguments":{"path":".env"}}}')"
READ_UNKNOWN_SNAPSHOT="$(run_mcp '{"jsonrpc":"2.0","id":24,"method":"resources/read","params":{"uri":"cortex://compact/tool-result/snapshot-does-not-exist"}}')"
record_output "$CALL_DENIED_ENV"
record_output "$READ_UNKNOWN_SNAPSHOT"

if printf '%s\n' "$CALL_DENIED_ENV" | valid_json; then
  pass "denied .env call JSON parses"
else
  fail "denied .env call JSON parses"
  SNAPSHOT_SAFETY_PASSED=false
fi
if json_assert "$CALL_DENIED_ENV" "
result = payload.get('result', {})
compact_ref = result.get('compact_ref', {})
assert compact_ref.get('readable') is False
assert compact_ref.get('snapshot_uri') in (None, '')
"; then
  pass "denied .env call emits no snapshot URI"
else
  fail "denied .env call emits no snapshot URI"
  SNAPSHOT_SAFETY_PASSED=false
fi

if printf '%s\n' "$READ_UNKNOWN_SNAPSHOT" | valid_json; then
  pass "unknown snapshot read JSON parses"
else
  fail "unknown snapshot read JSON parses"
  SNAPSHOT_SAFETY_PASSED=false
fi
if json_assert "$READ_UNKNOWN_SNAPSHOT" "assert payload.get('error') is not None"; then
  pass "unknown snapshot read returns MCP error"
else
  fail "unknown snapshot read returns MCP error"
  SNAPSHOT_SAFETY_PASSED=false
fi

SUMMARY_JSON=$(CALL_GIT_STATUS="$CALL_GIT_STATUS" \
CALL_FILES_READ="$CALL_FILES_READ" \
CALL_SEARCH_TEXT="$CALL_SEARCH_TEXT" \
CALL_GIT_DIFF="$CALL_GIT_DIFF" \
READ_FILE_SNAPSHOT="$READ_FILE_SNAPSHOT" \
READ_FILE_LIVE="$READ_FILE_LIVE" \
READ_SEARCH_SNAPSHOT="$READ_SEARCH_SNAPSHOT" \
ALL_OUTPUTS="$ALL_OUTPUTS" \
python3 - <<'PY'
import json
import os
import re

def load_env(name):
    raw = os.environ.get(name, "")
    return json.loads(raw) if raw.strip() else None

calls = [
    ("project.git.status", load_env("CALL_GIT_STATUS")),
    ("project.files.read", load_env("CALL_FILES_READ")),
    ("project.search_text", load_env("CALL_SEARCH_TEXT")),
    ("project.git.diff_summary", load_env("CALL_GIT_DIFF")),
]
reads = [
    load_env("READ_FILE_SNAPSHOT"),
    load_env("READ_FILE_LIVE"),
    load_env("READ_SEARCH_SNAPSHOT"),
]

compact_results = []
for _, payload in calls:
    if isinstance(payload, dict):
        compact = payload.get("result", {}).get("compact_result")
        if isinstance(compact, dict):
            compact_results.append(compact)

total_source_bytes = sum(int(item.get("source_byte_count", 0) or 0) for item in compact_results)
total_response_bytes = sum(int(item.get("response_byte_count", 0) or 0) for item in compact_results)
context_saved_bytes = total_source_bytes - total_response_bytes
savings_percent = round((context_saved_bytes / total_source_bytes) * 100, 2) if total_source_bytes else 0.0

# Determine resource kinds and validate size policy
def get_resource_kind(compact):
    kind = compact.get("kind", "unknown")
    if kind in ("file_preview", "search_hits", "directory_listing"):
        return "large_source_bounded"
    elif kind in ("git_status", "git_diff_summary", "provider_health"):
        return "metadata_allowed"
    return "unknown"

# Collect policy types from snapshot results and validate each snapshot
policies = set()
snapshot_size_policy_passed = True
snapshot_policy_failures = []

for compact in compact_results:
    policy_type = get_resource_kind(compact)
    resource_mode = compact.get("resource_mode", "unknown")
    source_bytes = int(compact.get("source_byte_count", 0) or 0)
    response_bytes = int(compact.get("response_byte_count", 0) or 0)
    kind = compact.get("kind", "unknown")
    
    # For snapshots read from MCP, validate resource_mode
    if "cortex://compact" in compact.get("live_resource_uri", "") or "cortex://compact" in compact.get("snapshot_resource_uri", ""):
        if resource_mode != "snapshot":
            snapshot_size_policy_passed = False
            snapshot_policy_failures.append(f"compact result has resource_mode={resource_mode}, expected 'snapshot'")
    
    # Response must be non-empty
    if response_bytes <= 0:
        snapshot_size_policy_passed = False
        snapshot_policy_failures.append(f"response_byte_count must be > 0, got {response_bytes}")
    
    # Source must be non-negative
    if source_bytes < 0:
        snapshot_size_policy_passed = False
        snapshot_policy_failures.append(f"source_byte_count must be >= 0, got {source_bytes}")
    
    # Apply policy-based validation
    if policy_type == "unknown":
        # Unknown kinds are only allowed if we can infer metadata_allowed as fallback
        # For now, unknown kinds without explicit proof are errors
        snapshot_size_policy_passed = False
        snapshot_policy_failures.append(f"unknown resource kind: {kind}")
    elif policy_type == "large_source_bounded" and source_bytes >= 1024:
        if response_bytes > source_bytes:
            snapshot_size_policy_passed = False
            snapshot_policy_failures.append(f"large_source_bounded violation: response={response_bytes} > source={source_bytes}")
    
    if policy_type != "unknown":
        policies.add(policy_type)

snapshot_size_policy = "mixed" if len(policies) > 1 else (list(policies)[0] if policies else "unknown")

# If snapshot_size_policy is unknown, the proof fails
if snapshot_size_policy == "unknown":
    snapshot_size_policy_passed = False
    if not snapshot_policy_failures:
        snapshot_policy_failures.append("no valid snapshot policies detected")

def mode_from_read(payload):
    try:
        text = payload["result"]["contents"][0]["text"]
        parsed = json.loads(text)
        return parsed.get("compact_result", {}).get("resource_mode")
    except Exception:
        return None

snapshot_reads = sum(1 for payload in reads if mode_from_read(payload) == "snapshot")
live_reads = sum(1 for payload in reads if mode_from_read(payload) == "live")

all_output = os.environ.get("ALL_OUTPUTS", "")
secret_re = re.compile(r"SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}", re.I)
secrets_detected = bool(secret_re.search(all_output))

live_provider_flags = [
    "CORTEX_ENABLE_REAL_PROVIDERS",
    "CORTEX_ENABLE_REAL_EXECUTION",
    "CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD",
    "CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD",
    "CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF",
]
live_provider_flags_disabled = all((os.environ.get(k, "").strip().lower() in ("", "0", "false", "no")) for k in live_provider_flags)

summary = {
    "proof": "mcp_ide_dogfood",
    "tools_called": 4,
    "resources_read": sum(1 for payload in reads if isinstance(payload, dict)),
    "snapshot_reads": snapshot_reads,
    "live_reads": live_reads,
    "total_source_bytes": total_source_bytes,
    "total_response_bytes": total_response_bytes,
    "context_saved_bytes": context_saved_bytes,
    "savings_percent": savings_percent,
    "secrets_detected": secrets_detected,
    "write_tools_used": False,
    "live_provider_flags_disabled": live_provider_flags_disabled,
    "snapshot_safety_passed": snapshot_size_policy_passed,
    "snapshot_size_policy_checked": True,
    "snapshot_size_policy": snapshot_size_policy,
    "snapshot_policy_failures": snapshot_policy_failures,
    "tool_names": [name for name, _ in calls],
}
print(json.dumps(summary, sort_keys=True))
PY
)

record_output "$SUMMARY_JSON"

if printf '%s\n' "$SUMMARY_JSON" | valid_json; then
  pass "summary JSON parses"
else
  fail "summary JSON parses"
fi

if SUMMARY_JSON="$SUMMARY_JSON" python3 - <<'PY'
import json
import os

summary = json.loads(os.environ["SUMMARY_JSON"])
assert summary["tools_called"] >= 4
assert summary["resources_read"] >= 1
assert summary["snapshot_reads"] >= 1
assert summary["live_reads"] >= 0
assert summary["savings_percent"] > 0
assert summary["write_tools_used"] is False
assert summary["live_provider_flags_disabled"] is True
assert summary["secrets_detected"] is False
assert summary["snapshot_size_policy_checked"] is True
assert summary["snapshot_size_policy"] in ("large_source_bounded", "metadata_allowed", "mixed"), \
    f"snapshot_size_policy must be one of (large_source_bounded, metadata_allowed, mixed), got {summary['snapshot_size_policy']}"
assert summary["snapshot_safety_passed"] is True, \
    f"snapshot_safety_passed must be True; failures: {summary.get('snapshot_policy_failures', [])}"
assert summary.get("snapshot_policy_failures", []) == [], \
    f"snapshot_policy_failures must be empty, got {summary.get('snapshot_policy_failures', [])}"
PY
then
  pass "summary invariants hold"
else
  fail "summary invariants hold"
fi

if printf '%s\n' "$ALL_OUTPUTS" | grep -qiE "$SECRET_RE"; then
  fail "no secrets in transcript"
  SNAPSHOT_SAFETY_PASSED=false
else
  pass "no secrets in transcript"
fi

if printf '%s\n' "$ALL_OUTPUTS" | grep -qiE "$PRIVATE_KEY_RE"; then
  fail "no private key markers in transcript"
  SNAPSHOT_SAFETY_PASSED=false
else
  pass "no private key markers in transcript"
fi

if [[ "$SNAPSHOT_SAFETY_PASSED" == "true" ]]; then
  pass "snapshot safety checks passed"
else
  fail "snapshot safety checks passed"
fi

FINAL_STATUS="pass"
if [[ "$FAIL" -gt 0 ]]; then
  FINAL_STATUS="fail"
fi

FINAL_JSON=$(SUMMARY_JSON="$SUMMARY_JSON" PASS="$PASS" FAIL="$FAIL" WARN="$WARN" FINAL_STATUS="$FINAL_STATUS" SNAPSHOT_SAFETY_PASSED="$SNAPSHOT_SAFETY_PASSED" python3 - <<'PY'
import json
import os

summary = json.loads(os.environ["SUMMARY_JSON"])
summary["status"] = os.environ["FINAL_STATUS"]
summary["pass"] = int(os.environ["PASS"])
summary["fail"] = int(os.environ["FAIL"])
summary["warn"] = int(os.environ["WARN"])
summary["snapshot_safety_passed"] = os.environ["SNAPSHOT_SAFETY_PASSED"].lower() == "true"
print(json.dumps(summary, sort_keys=True))
PY
)

if [[ "$JSON_MODE" == "true" ]]; then
  printf '%s\n' "$FINAL_JSON"
else
  log_line "--- context/token savings summary ---"
  printf '%s\n' "$FINAL_JSON" | python3 -m json.tool
  log_line ""
  log_line "=== MCP IDE Dogfood Proof: $PASS passed, $FAIL failed, $WARN warned ==="
fi

[ "$FAIL" -eq 0 ] || exit 1
