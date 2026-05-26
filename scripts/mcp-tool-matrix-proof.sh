#!/usr/bin/env bash
set -euo pipefail

PASS=0
FAIL=0

pass() { echo "  PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL + 1)); }

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

if [[ -f "$ROOT/.env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source "$ROOT/.env"
  set +a
fi

if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-false}" != "true" && "${CORTEX_ENABLE_OLLAMA:-false}" != "true" ]]; then
  echo "FAIL: real MCP matrix requires CORTEX_ENABLE_REAL_PROVIDERS=true or CORTEX_ENABLE_OLLAMA=true"
  exit 1
fi

if [[ "${CORTEX_ENABLE_REAL_EXECUTION:-false}" != "true" ]]; then
  echo "FAIL: real MCP matrix requires CORTEX_ENABLE_REAL_EXECUTION=true"
  exit 1
fi

export CORTEX_ALLOW_MOCK_FALLBACK=false
export CORTEX_PROVIDER_MODE="${CORTEX_PROVIDER_MODE:-auto}"
export CORTEX_MCP_PROVIDER_MODE="${CORTEX_MCP_PROVIDER_MODE:-auto}"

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

TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR/data"
mkdir -p "$CORTEX_DATA_DIR"

echo "=== MCP Tool Matrix Proof ==="
echo "$BIN_MODE"
echo "CORTEX_DATA_DIR=$CORTEX_DATA_DIR"

export ROOT

if python3 - <<'PY'
import json
import os
import re
import subprocess
import sys
import time

ROOT = os.environ["ROOT"]
MCP = [os.path.join(ROOT, "scripts", "run-cortex-mcp.sh")]
SECRET_RE = re.compile(
    r"SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|BEGIN [A-Z ]*PRIVATE KEY",
    re.I,
)
DEFAULT_TOOLS = [
    "cortex.submit",
    "cortex.status",
    "cortex.result",
    "cortex.run",
    "cortex.batch",
    "cortex.resume_context",
    "cortex.write_plan_dry_run",
    "cortex.write_executor_decision_dry_run",
    "project.git.status",
    "project.files.read",
    "project.files.list",
    "project.search_text",
    "project.git.diff_summary",
    "cortex.provider.health",
]

all_outputs = []
called_tools = []
passes = 0
fails = 0


def ok(label: str) -> None:
    global passes
    passes += 1
    print(f"  PASS: {label}")


def bad(label: str, detail: str | None = None) -> None:
    global fails
    fails += 1
    print(f"  FAIL: {label}")
    if detail:
        print(detail)


def request_lines(*requests: dict) -> list[dict]:
    payload = "\n".join(json.dumps(request) for request in requests) + "\n"
    proc = subprocess.run(MCP, input=payload, text=True, capture_output=True, env=os.environ.copy())
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr.strip() or f"mcp exited {proc.returncode}")
    lines = [line for line in proc.stdout.splitlines() if line.strip()]
    parsed = [json.loads(line) for line in lines]
    all_outputs.extend(lines)
    return parsed


def initialized_request(request: dict) -> dict:
    responses = request_lines(
        {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "mcp-tool-matrix-proof", "version": "1"},
            },
        },
        request,
    )
    if len(responses) < 2:
        raise RuntimeError("missing MCP response")
    return responses[-1]


def tools_list(include_hidden: bool = False) -> list[str]:
    response = initialized_request(
        {
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {"include_hidden": True} if include_hidden else {},
        }
    )
    if "result" not in response:
        raise RuntimeError(json.dumps(response))
    return [tool["name"] for tool in response["result"]["tools"]]


def call_tool(name: str, arguments: dict) -> dict:
    called_tools.append(name)
    response = initialized_request(
        {
            "jsonrpc": "2.0",
            "id": 10 + len(called_tools),
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        }
    )
    if "error" in response:
        raise RuntimeError(json.dumps(response))
    return response["result"]


def poll_job(job_id: str) -> tuple[dict, dict]:
    last_status = None
    for _ in range(80):
        last_status = call_tool("cortex.status", {"job_id": job_id})
        if last_status.get("state") in {"done", "failed"}:
            break
        time.sleep(0.1)
    if last_status is None:
        raise RuntimeError("job status missing")
    result = call_tool("cortex.result", {"job_id": job_id})
    if result.get("status") == "not_ready":
        for _ in range(40):
            time.sleep(0.1)
            result = call_tool("cortex.result", {"job_id": job_id})
            if result.get("status") != "not_ready":
                break
    return last_status, result


try:
    default_tools = tools_list()
    if default_tools == DEFAULT_TOOLS:
        ok("tools/list default surface is curated to 14 tools")
    else:
        bad("tools/list default surface is curated to 14 tools", json.dumps(default_tools, indent=2))

    hidden_tools = tools_list(include_hidden=True)
    if len(hidden_tools) == 39 and set(DEFAULT_TOOLS).issubset(hidden_tools):
        ok("tools/list include_hidden restores the full 39-tool surface")
    else:
        bad("tools/list include_hidden restores the full 39-tool surface", json.dumps(hidden_tools, indent=2))

    run_result = call_tool(
        "cortex.run",
        {
            "tool": "worker.answer_simple",
            "text": "Reply with exactly the uppercase token OK and nothing else.",
            "project_id": "matrix-live",
        },
    )
    if run_result.get("output") == "OK":
        ok("cortex.run returns exact OK in live mode")
    else:
        bad("cortex.run returns exact OK in live mode", json.dumps(run_result, indent=2))

    submit_result = call_tool(
        "cortex.submit",
        {
            "tool": "worker.answer_simple",
            "text": "Reply with exactly the uppercase token OK and nothing else.",
            "project_id": "matrix-live",
            "route_policy": "auto",
        },
    )
    submit_status, submit_output = poll_job(submit_result["job_id"])
    if submit_status.get("state") == "done" and submit_output.get("output") == "OK":
        ok("cortex.submit/status/result completes a live job")
    else:
        bad(
            "cortex.submit/status/result completes a live job",
            json.dumps({"status": submit_status, "result": submit_output}, indent=2),
        )

    batch_result = call_tool(
        "cortex.batch",
        {
            "project_id": "matrix-live",
            "route_policy": "auto",
            "jobs": [
                {"tool": "worker.answer_simple", "text": "Reply with exactly the uppercase token OK and nothing else."},
                {"tool": "worker.answer_simple", "text": "Reply with exactly the uppercase token OK and nothing else."},
            ],
        },
    )
    batch_state = batch_result
    for _ in range(80):
        if batch_state.get("done_count") == 2 and batch_state.get("failed_count") == 0:
            break
        time.sleep(0.1)
        batch_state = call_tool("cortex.batch", {"batch_id": batch_result["batch_id"]})
    child_results = [
        call_tool("cortex.result", {"job_id": job_id}) for job_id in batch_state.get("child_job_ids", [])
    ]
    if (
        batch_state.get("done_count") == 2
        and batch_state.get("failed_count") == 0
        and len(child_results) == 2
        and all(result.get("output") == "OK" for result in child_results)
    ):
        ok("cortex.batch completes both live child jobs")
    else:
        bad(
            "cortex.batch completes both live child jobs",
            json.dumps({"batch": batch_state, "children": child_results}, indent=2),
        )

    resume_result = call_tool("cortex.resume_context", {"project_id": "matrix-live"})
    if resume_result.get("project_id") == "matrix-live" and len(resume_result.get("recent_jobs", [])) >= 4:
        ok("cortex.resume_context reports recent matrix-live jobs")
    else:
        bad("cortex.resume_context reports recent matrix-live jobs", json.dumps(resume_result, indent=2))

    plan_result = call_tool(
        "cortex.write_plan_dry_run",
        {
            "path": "README.md",
            "kind": "replace",
            "summary": "matrix tool proof",
            "proposed_text": "matrix tool proof body",
            "project_root": ".",
        },
    )
    if plan_result.get("dry_run_only") is True and plan_result.get("execution_enabled") is False and "plan" in plan_result:
        ok("cortex.write_plan_dry_run stays dry-run only")
    else:
        bad("cortex.write_plan_dry_run stays dry-run only", json.dumps(plan_result, indent=2))

    decision_result = call_tool(
        "cortex.write_executor_decision_dry_run",
        {
            "path": "README.md",
            "kind": "replace",
            "summary": "matrix tool proof",
            "proposed_text": "matrix tool proof body",
            "project_root": ".",
            "mode": "fixture_only",
        },
    )
    if (
        decision_result.get("dry_run_only") is True
        and decision_result.get("executor_mode") == "fixture_only"
        and "decision" in decision_result
    ):
        ok("cortex.write_executor_decision_dry_run stays dry-run only")
    else:
        bad("cortex.write_executor_decision_dry_run stays dry-run only", json.dumps(decision_result, indent=2))

    git_status = call_tool("project.git.status", {})
    if git_status.get("compact_result", {}).get("kind") == "git_status":
        ok("project.git.status returns a compact git status result")
    else:
        bad("project.git.status returns a compact git status result", json.dumps(git_status, indent=2))

    file_read = call_tool("project.files.read", {"path": "README.md"})
    if file_read.get("compact_result", {}).get("kind") == "file_preview":
        ok("project.files.read returns a bounded file preview")
    else:
        bad("project.files.read returns a bounded file preview", json.dumps(file_read, indent=2))

    file_deny = call_tool("project.files.read", {"path": ".env"})
    if file_deny.get("compact_result", {}).get("status") == "denied":
        ok("project.files.read denies .env access")
    else:
        bad("project.files.read denies .env access", json.dumps(file_deny, indent=2))

    file_list = call_tool("project.files.list", {"path": "."})
    if file_list.get("compact_result", {}).get("kind") == "file_list":
        ok("project.files.list returns a bounded directory listing")
    else:
        bad("project.files.list returns a bounded directory listing", json.dumps(file_list, indent=2))

    search_result = call_tool("project.search_text", {"query": "cortex"})
    if search_result.get("compact_result", {}).get("kind") == "search_hits":
        ok("project.search_text returns capped search hits")
    else:
        bad("project.search_text returns capped search hits", json.dumps(search_result, indent=2))

    diff_result = call_tool("project.git.diff_summary", {})
    if diff_result.get("compact_result", {}).get("kind") == "git_diff_summary":
        ok("project.git.diff_summary returns a compact diff summary")
    else:
        bad("project.git.diff_summary returns a compact diff summary", json.dumps(diff_result, indent=2))

    provider_health = call_tool("cortex.provider.health", {})
    if provider_health.get("compact_result", {}).get("kind") == "provider_health":
        ok("cortex.provider.health returns provider metadata")
    else:
        bad("cortex.provider.health returns provider metadata", json.dumps(provider_health, indent=2))

    called_default = set(called_tools)
    if called_default >= set(DEFAULT_TOOLS):
        ok("live matrix exercised every default advertised tool")
    else:
        missing = sorted(set(DEFAULT_TOOLS) - called_default)
        bad("live matrix exercised every default advertised tool", json.dumps(missing, indent=2))

    joined_output = "\n".join(all_outputs)
    if SECRET_RE.search(joined_output) is None:
        ok("matrix outputs do not leak secret-like content")
    else:
        bad("matrix outputs do not leak secret-like content")

except Exception as exc:
    bad("advertised MCP live matrix", str(exc))

print(f"advertised_matrix: {passes} passed, {fails} failed")
sys.exit(1 if fails else 0)
PY
then
  pass "advertised MCP live matrix"
else
  fail "advertised MCP live matrix"
fi

HIDDEN_PROOFS=(
  "scripts/mcp-write-safety-metadata-proof.sh"
  "scripts/mcp-write-preflight-metadata-proof.sh"
  "scripts/mcp-execute-real-boundary-proof.sh"
  "scripts/mcp-approval-signing-boundary-proof.sh"
  "scripts/mcp-recovery-boundary-proof.sh"
  "scripts/mcp-write-readiness-freeze-proof.sh"
  "scripts/mcp-architecture-next-proof.sh"
  "scripts/mcp-validation-chain-boundary-proof.sh"
  "scripts/mcp-explicit-enablement-boundary-proof.sh"
  "scripts/mcp-repo-executor-boundary-proof.sh"
)

for proof in "${HIDDEN_PROOFS[@]}"; do
  echo "--- $(basename "$proof") ---"
  if CORTEX_BIN="${CORTEX_BIN_RESOLVED:-}" "$ROOT/$proof"; then
    pass "$(basename "$proof")"
  else
    fail "$(basename "$proof")"
  fi
done

echo
echo "=== MCP Tool Matrix Proof: $PASS passed, $FAIL failed ==="
[[ "$FAIL" -eq 0 ]]