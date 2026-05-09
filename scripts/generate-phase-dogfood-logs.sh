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
PHASE_NAME = os.environ.get("PHASE_NAME", "phase1.69")
LOG_DIR = ROOT / "artifacts" / "logs"
LOG_DIR.mkdir(parents=True, exist_ok=True)
SAFE_LOG = LOG_DIR / f"{PHASE_NAME}-safe-dogfood.log"
SAFE_JSON = LOG_DIR / f"{PHASE_NAME}-safe-dogfood.json"
WORKFLOW_JSON = LOG_DIR / f"{PHASE_NAME}-partner-workflow-dogfood.json"
LOOP_JSON = LOG_DIR / f"{PHASE_NAME}-provider-loop-matrix.json"
LIVE_PROVIDER_JSON = LOG_DIR / f"{PHASE_NAME}-live-provider-dogfood.json"
LIVE_WORKFLOW_JSON = LOG_DIR / f"{PHASE_NAME}-live-partner-workflow-dogfood.json"
NATIVE_LOOP_JSON = LOG_DIR / f"{PHASE_NAME}-native-loop-live-proof.json"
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


def parse_token_status(output: str, label: str) -> str:
    match = re.search(rf"{re.escape(label)}:\s*([A-Z]+)", output)
    return match.group(1) if match else "UNKNOWN"


def env_true(name: str) -> bool:
    return os.environ.get(name, "false") == "true"


def write_json(path: Path, payload: dict) -> None:
    text = json.dumps(payload, indent=2) + "\n"
    check_secret(text, str(path))
    path.write_text(text, encoding="utf-8")


def run_json_script(command: list[str], env: dict[str, str], context: str) -> dict:
    completed = run_command(command, env)
    output = (completed.stdout or "") + (completed.stderr or "")
    check_secret(output, context)
    if completed.returncode != 0:
        die(f"failed to generate {context}")
    try:
        return json.loads(completed.stdout)
    except json.JSONDecodeError as exc:
        die(f"invalid json for {context}: {exc}")


def env_gated_payload(head_sha: str, command: str) -> dict:
    return {
        "head_sha": head_sha,
        "phase_name": PHASE_NAME,
        "status": "not_run",
        "reason": "env-gated",
        "live_provider_dogfood": os.environ.get("CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD", "false"),
        "live_partner_workflow_dogfood": os.environ.get("CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD", "false"),
        "native_loop_live_proof": os.environ.get("CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF", "false"),
        "real_providers": os.environ.get("CORTEX_ENABLE_REAL_PROVIDERS", "false"),
        "real_execution": os.environ.get("CORTEX_ENABLE_REAL_EXECUTION", "false"),
        "command": command,
    }


def main() -> int:
    if len(sys.argv) != 1:
        die("usage: PHASE_NAME=phase1.69 ./scripts/generate-phase-dogfood-logs.sh")

    head_sha = git_head()
    safe_env = os.environ.copy()
    safe_env["CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD"] = "false"
    safe_env["CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD"] = "false"
    safe_env["CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF"] = "false"
    safe_env["CORTEX_ENABLE_REAL_PROVIDERS"] = "false"
    safe_env["CORTEX_ENABLE_REAL_EXECUTION"] = "false"

    sections: list[tuple[str, list[str]]] = [
        ("live-provider-dogfood", ["./scripts/live-provider-dogfood.sh"]),
        ("live-partner-workflow-dogfood", ["./scripts/live-partner-workflow-dogfood.sh"]),
        ("provider-loop-matrix-proof", ["./scripts/provider-loop-matrix-proof.sh"]),
        ("native-loop-live-proof", ["./scripts/native-loop-live-proof.sh"]),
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

    workflow_payload = run_json_script(
        ["./scripts/live-partner-workflow-dogfood.sh", "--json"],
        safe_env,
        "safe partner workflow json",
    )
    write_json(WORKFLOW_JSON, workflow_payload)

    loop_payload = run_json_script(
        ["./scripts/provider-loop-matrix-proof.sh", "--json"],
        safe_env,
        "safe provider loop matrix json",
    )
    write_json(LOOP_JSON, loop_payload)

    token_output = text_outputs["token-optimization-proof"]
    safe_summary = {
        "head_sha": head_sha,
        "phase_name": PHASE_NAME,
        "log": str(SAFE_LOG.relative_to(ROOT)),
        "live_provider_dogfood": "skip",
        "live_partner_workflow_dogfood": workflow_payload.get("status", "unknown"),
        "provider_loop_matrix_proof": loop_payload.get("status", "unknown"),
        "native_loop_live_proof": "not_run",
        "token_optimization_proof": {
            "partner_workflow_proof": parse_token_status(token_output, "partner_workflow_proof"),
            "tool_backed_large_proof": parse_token_status(token_output, "tool_backed_large_proof"),
        },
        "partner_workflow_json": str(WORKFLOW_JSON.relative_to(ROOT)),
        "provider_loop_matrix_json": str(LOOP_JSON.relative_to(ROOT)),
        "live_provider_json": str(LIVE_PROVIDER_JSON.relative_to(ROOT)),
        "live_partner_workflow_json": str(LIVE_WORKFLOW_JSON.relative_to(ROOT)),
        "native_loop_live_json": str(NATIVE_LOOP_JSON.relative_to(ROOT)),
    }
    write_json(SAFE_JSON, safe_summary)

    live_provider_gate = env_true("CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD")
    live_workflow_gate = env_true("CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD")
    native_loop_gate = env_true("CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF")
    real_providers = env_true("CORTEX_ENABLE_REAL_PROVIDERS")
    real_execution = env_true("CORTEX_ENABLE_REAL_EXECUTION")

    if live_provider_gate and real_providers and real_execution:
        payload = run_json_script(
            ["./scripts/live-provider-dogfood.sh", "--json"],
            os.environ.copy(),
            "live provider dogfood json",
        )
        write_json(LIVE_PROVIDER_JSON, payload)
    else:
        write_json(
            LIVE_PROVIDER_JSON,
            env_gated_payload(head_sha, "./scripts/live-provider-dogfood.sh --json"),
        )

    if live_workflow_gate and real_providers and real_execution:
        payload = run_json_script(
            ["./scripts/live-partner-workflow-dogfood.sh", "--json"],
            os.environ.copy(),
            "live partner workflow dogfood json",
        )
        write_json(LIVE_WORKFLOW_JSON, payload)
    else:
        write_json(
            LIVE_WORKFLOW_JSON,
            env_gated_payload(head_sha, "./scripts/live-partner-workflow-dogfood.sh --json"),
        )

    if native_loop_gate and real_providers and real_execution:
        payload = run_json_script(
            ["./scripts/native-loop-live-proof.sh", "--json"],
            os.environ.copy(),
            "native loop live proof json",
        )
        write_json(NATIVE_LOOP_JSON, payload)
    else:
        write_json(
            NATIVE_LOOP_JSON,
            env_gated_payload(head_sha, "./scripts/native-loop-live-proof.sh --json"),
        )

    return status


if __name__ == "__main__":
    raise SystemExit(main())
PY
