#!/usr/bin/env bash
set -euo pipefail

exec python3 - "$@" <<'PY'
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path.cwd()
PHASE_NAME = os.environ.get("PHASE_NAME", "phase1.68")
LOG_DIR = ROOT / "artifacts" / "logs"
LOG_DIR.mkdir(parents=True, exist_ok=True)
SAFE_LOG = LOG_DIR / f"{PHASE_NAME}-safe-dogfood.log"
SAFE_JSON = LOG_DIR / f"{PHASE_NAME}-safe-dogfood.json"
WORKFLOW_JSON = LOG_DIR / f"{PHASE_NAME}-partner-workflow-dogfood.json"
LOOP_JSON = LOG_DIR / f"{PHASE_NAME}-provider-loop-matrix.json"
LIVE_JSON = LOG_DIR / f"{PHASE_NAME}-live-dogfood.json"
SECRET_RE = re.compile(
    r"(sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|BEGIN [A-Z ]*PRIVATE KEY|OPENROUTER_API_KEY=|GROQ_API_KEY=|GEMINI_API_KEY=|CEREBRAS_API_KEY=)"
)


def die(message: str) -> None:
    print(message, file=sys.stderr)
    raise SystemExit(1)


def run_command(args: list[str], env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, env=env)


def check_secret(text: str, context: str) -> None:
    if SECRET_RE.search(text or ""):
        die(f"secret-like material detected in {context}")


def git_head() -> str:
    completed = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    return completed.stdout.strip()


def parse_live_provider_status(output: str, returncode: int) -> str:
    if returncode != 0:
        return "fail"
    if "SKIP" in output:
        return "skip"
    return "pass"


def parse_token_status(output: str, label: str) -> str:
    match = re.search(rf"{re.escape(label)}:\s*([A-Z]+)", output)
    return match.group(1) if match else "UNKNOWN"


def main() -> int:
    if len(sys.argv) != 1:
        die("usage: PHASE_NAME=phase1.68 ./scripts/generate-phase-dogfood-logs.sh")

    safe_env = os.environ.copy()
    safe_env["CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD"] = "false"
    safe_env["CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD"] = "false"
    safe_env["CORTEX_ENABLE_REAL_PROVIDERS"] = "false"
    safe_env["CORTEX_ENABLE_REAL_EXECUTION"] = "false"

    sections: list[tuple[str, list[str]]] = [
        ("live-provider-dogfood", ["./scripts/live-provider-dogfood.sh"]),
        ("live-partner-workflow-dogfood", ["./scripts/live-partner-workflow-dogfood.sh"]),
        ("provider-loop-matrix-proof", ["./scripts/provider-loop-matrix-proof.sh"]),
        ("token-optimization-proof", ["./scripts/token-optimization-proof.sh"]),
    ]

    text_outputs: dict[str, str] = {}
    status = 0
    with SAFE_LOG.open("w", encoding="utf-8") as log_handle:
        for name, command in sections:
            completed = run_command(command, safe_env)
            output = (completed.stdout or "") + (completed.stderr or "")
            check_secret(output, f"{name} output")
            text_outputs[name] = output
            log_handle.write(f"=== {name} ===\n")
            log_handle.write(output)
            if not output.endswith("\n"):
                log_handle.write("\n")
            if completed.returncode != 0:
                status = 1
                log_handle.write(f"[status] FAIL {name} ({completed.returncode})\n\n")
            else:
                log_handle.write(f"[status] PASS {name}\n\n")

    workflow_completed = run_command(["./scripts/live-partner-workflow-dogfood.sh", "--json"], safe_env)
    workflow_output = (workflow_completed.stdout or "") + (workflow_completed.stderr or "")
    check_secret(workflow_output, "live partner workflow json")
    if workflow_completed.returncode != 0:
        die("failed to generate partner workflow dogfood json")
    try:
        workflow_payload = json.loads(workflow_completed.stdout)
    except json.JSONDecodeError as exc:
        die(f"invalid partner workflow dogfood json: {exc}")
    WORKFLOW_JSON.write_text(json.dumps(workflow_payload, indent=2) + "\n", encoding="utf-8")

    loop_completed = run_command(["./scripts/provider-loop-matrix-proof.sh", "--json"], safe_env)
    loop_output = (loop_completed.stdout or "") + (loop_completed.stderr or "")
    check_secret(loop_output, "provider loop matrix json")
    if loop_completed.returncode != 0:
        die("failed to generate provider loop matrix json")
    try:
        loop_payload = json.loads(loop_completed.stdout)
    except json.JSONDecodeError as exc:
        die(f"invalid provider loop matrix json: {exc}")
    LOOP_JSON.write_text(json.dumps(loop_payload, indent=2) + "\n", encoding="utf-8")

    token_output = text_outputs["token-optimization-proof"]
    safe_summary = {
        "head_sha": git_head(),
        "phase_name": PHASE_NAME,
        "log": str(SAFE_LOG.relative_to(ROOT)),
        "live_provider_dogfood": parse_live_provider_status(
            text_outputs["live-provider-dogfood"], 0
        ),
        "live_partner_workflow_dogfood": workflow_payload.get("status", "unknown"),
        "provider_loop_matrix_proof": loop_payload.get("status", "unknown"),
        "token_optimization_proof": {
            "partner_workflow_proof": parse_token_status(token_output, "partner_workflow_proof"),
            "tool_backed_large_proof": parse_token_status(token_output, "tool_backed_large_proof"),
        },
        "partner_workflow_json": str(WORKFLOW_JSON.relative_to(ROOT)),
        "provider_loop_matrix_json": str(LOOP_JSON.relative_to(ROOT)),
    }
    SAFE_JSON.write_text(json.dumps(safe_summary, indent=2) + "\n", encoding="utf-8")

    live_summary = {
        "head_sha": git_head(),
        "phase_name": PHASE_NAME,
        "status": "not_run",
        "reason": "env-gated",
        "live_provider_dogfood": os.environ.get("CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD", "false"),
        "live_partner_workflow_dogfood": os.environ.get("CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD", "false"),
        "real_providers": os.environ.get("CORTEX_ENABLE_REAL_PROVIDERS", "false"),
        "real_execution": os.environ.get("CORTEX_ENABLE_REAL_EXECUTION", "false"),
    }
    LIVE_JSON.write_text(json.dumps(live_summary, indent=2) + "\n", encoding="utf-8")

    return status


if __name__ == "__main__":
    raise SystemExit(main())
PY