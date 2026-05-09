#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_RELEASE_MODE:-false}" != "true" && "${CORTEX_FINAL_RELEASE_STRICT:-false}" != "true" ]]; then
    echo "Note: generate-phase-dogfood-logs.sh is a release-mode helper. For normal review use scripts/package-code-review-bundle.sh" >&2
fi

exec python3 - "$@" <<'PY'
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path.cwd()
PHASE_NAME = os.environ.get("PHASE_NAME", "phase1.70")
LOG_DIR = ROOT / "artifacts" / "logs"
LOG_DIR.mkdir(parents=True, exist_ok=True)
SAFE_LOG = LOG_DIR / f"{PHASE_NAME}-safe-dogfood.log"
SAFE_JSON = LOG_DIR / f"{PHASE_NAME}-safe-dogfood.json"
WORKFLOW_JSON = LOG_DIR / f"{PHASE_NAME}-partner-workflow-dogfood.json"
LOOP_JSON = LOG_DIR / f"{PHASE_NAME}-provider-loop-matrix.json"
LIVE_PROVIDER_JSON = LOG_DIR / f"{PHASE_NAME}-live-provider-dogfood.json"
LIVE_PARTNER_JSON = LOG_DIR / f"{PHASE_NAME}-live-partner-workflow-dogfood.json"
NATIVE_LOOP_JSON = LOG_DIR / f"{PHASE_NAME}-native-loop-live-proof.json"
SECRET_PATTERNS = [
    "s" "k-" + r"[A-Za-z0-9]{20,}",
    "AI" "za" + r"[0-9A-Za-z_-]{20,}",
    "g" "sk_" + r"[A-Za-z0-9]{20,}",
    "c" "sk_" + r"[A-Za-z0-9]{20,}",
    "ghp_" + r"[A-Za-z0-9]{20,}",
    "BEGIN [A-Z ]*PRIVATE" " KEY",
    "OPENROUTER" "_API_KEY=",
    "GROQ" "_API_KEY=",
    "GEMINI" "_API_KEY=",
    "CEREBRAS" "_API_KEY=",
]
SECRET_RE = re.compile("|".join(f"(?:{pattern})" for pattern in SECRET_PATTERNS))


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


def live_mode_enabled(*names: str) -> bool:
    return all(os.environ.get(name, "false") == "true" for name in names)


def cleanup_phase_outputs() -> None:
    for path in LOG_DIR.glob(f"{PHASE_NAME}-*.json"):
        path.unlink(missing_ok=True)
    for path in LOG_DIR.glob(f"{PHASE_NAME}-*.log"):
        path.unlink(missing_ok=True)


def write_json(path: Path, payload: dict) -> None:
    path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")


def env_gated_payload(script_name: str) -> dict:
    return {
        "head_sha": git_head(),
        "phase_name": PHASE_NAME,
        "script": script_name,
        "status": "not_run",
        "reason": "env-gated",
        "live_provider_dogfood": os.environ.get("CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD", "false"),
        "live_partner_workflow_dogfood": os.environ.get("CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD", "false"),
        "native_loop_live_proof": os.environ.get("CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF", "false"),
        "real_providers": os.environ.get("CORTEX_ENABLE_REAL_PROVIDERS", "false"),
        "real_execution": os.environ.get("CORTEX_ENABLE_REAL_EXECUTION", "false"),
    }


def run_json_command(args: list[str], env: dict[str, str]) -> dict:
    completed = run_command(args, env)
    output = (completed.stdout or "") + (completed.stderr or "")
    check_secret(output, f"{' '.join(args)} output")
    if completed.returncode != 0:
        die(f"failed to generate {' '.join(args)}")
    try:
        return json.loads(completed.stdout)
    except json.JSONDecodeError as exc:
        die(f"invalid json from {' '.join(args)}: {exc}")


def main() -> int:
    if len(sys.argv) != 1:
        die("usage: PHASE_NAME=phase1.70 ./scripts/generate-phase-dogfood-logs.sh")

    cleanup_phase_outputs()

    safe_env = os.environ.copy()
    safe_env["CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD"] = "false"
    safe_env["CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD"] = "false"
    safe_env["CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF"] = "false"
    safe_env["CORTEX_ENABLE_REAL_PROVIDERS"] = "false"
    safe_env["CORTEX_ENABLE_REAL_EXECUTION"] = "false"

    sections: list[tuple[str, list[str]]] = [
        ("live-provider-dogfood", ["./scripts/live-provider-dogfood.sh"]),
        ("live-partner-workflow-dogfood", ["./scripts/live-partner-workflow-dogfood.sh"]),
        ("native-loop-live-proof", ["./scripts/native-loop-live-proof.sh"]),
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

    workflow_payload = run_json_command(["./scripts/live-partner-workflow-dogfood.sh", "--json"], safe_env)
    write_json(WORKFLOW_JSON, workflow_payload)

    loop_env = os.environ.copy()
    if not live_mode_enabled(
        "CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD",
        "CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD",
        "CORTEX_ENABLE_REAL_PROVIDERS",
        "CORTEX_ENABLE_REAL_EXECUTION",
    ):
        loop_env = safe_env
    loop_payload = run_json_command(["./scripts/provider-loop-matrix-proof.sh", "--json"], loop_env)
    write_json(LOOP_JSON, loop_payload)

    if live_mode_enabled(
        "CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD",
        "CORTEX_ENABLE_REAL_PROVIDERS",
        "CORTEX_ENABLE_REAL_EXECUTION",
    ):
        live_provider_payload = run_json_command(["./scripts/live-provider-dogfood.sh", "--json"], os.environ.copy())
    else:
        live_provider_payload = env_gated_payload("live-provider-dogfood")
    write_json(LIVE_PROVIDER_JSON, live_provider_payload)

    if live_mode_enabled(
        "CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD",
        "CORTEX_ENABLE_REAL_PROVIDERS",
        "CORTEX_ENABLE_REAL_EXECUTION",
    ):
        live_partner_payload = run_json_command(["./scripts/live-partner-workflow-dogfood.sh", "--json"], os.environ.copy())
    else:
        live_partner_payload = env_gated_payload("live-partner-workflow-dogfood")
    write_json(LIVE_PARTNER_JSON, live_partner_payload)

    if live_mode_enabled(
        "CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF",
        "CORTEX_ENABLE_REAL_PROVIDERS",
        "CORTEX_ENABLE_REAL_EXECUTION",
    ):
        native_loop_payload = run_json_command(["./scripts/native-loop-live-proof.sh", "--json"], os.environ.copy())
    else:
        native_loop_payload = env_gated_payload("native-loop-live-proof")
    write_json(NATIVE_LOOP_JSON, native_loop_payload)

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
        "native_loop_live_proof": native_loop_payload.get("status", "unknown"),
        "token_optimization_proof": {
            "partner_workflow_proof": parse_token_status(token_output, "partner_workflow_proof"),
            "tool_backed_large_proof": parse_token_status(token_output, "tool_backed_large_proof"),
        },
        "partner_workflow_json": str(WORKFLOW_JSON.relative_to(ROOT)),
        "provider_loop_matrix_json": str(LOOP_JSON.relative_to(ROOT)),
        "live_provider_json": str(LIVE_PROVIDER_JSON.relative_to(ROOT)),
        "live_partner_workflow_json": str(LIVE_PARTNER_JSON.relative_to(ROOT)),
        "native_loop_live_json": str(NATIVE_LOOP_JSON.relative_to(ROOT)),
    }
    write_json(SAFE_JSON, safe_summary)

    return status


if __name__ == "__main__":
    raise SystemExit(main())
PY