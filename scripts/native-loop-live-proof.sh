#!/usr/bin/env bash
set -euo pipefail

exec python3 - "$@" <<'PY'
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path.cwd()
BIN = ["cargo", "run", "--quiet", "--bin", "cortex", "--"]
TASK = "Use project.git.status, then summarize repository state in one short sentence."
SECRET_RE = re.compile(
    r"(sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|BEGIN [A-Z ]*PRIVATE KEY|OPENROUTER_API_KEY=|GROQ_API_KEY=|GEMINI_API_KEY=|CEREBRAS_API_KEY=)"
)
ALLOWED_LIVE_STATUSES = {
    "success",
    "no_tool_call",
    "unsupported_tools",
    "rate_limited",
    "auth_error",
    "model_not_found",
    "empty_output",
    "denied_tool",
    "provider_error",
    "timeout",
    "skipped_not_configured",
}
MATRIX = [
    ("ollama", "qwen3.5:4b"),
    ("groq", "llama-3.3-70b-versatile"),
    ("cerebras", "gpt-oss-120b"),
    ("gemini", "gemini-2.5-flash-lite"),
    ("openrouter", "meta-llama/llama-3.2-3b-instruct:free"),
    ("gemini", "gemini-2.0-flash-lite"),
    ("openrouter", "openrouter/free"),
]


def die(message: str) -> None:
    print(message, file=sys.stderr)
    raise SystemExit(1)


def run_command(args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True)


def cap_preview(text: str, limit: int) -> str:
    compact = " ".join(text.split())
    if len(compact) <= limit:
        return compact
    return compact[: limit - 3] + "..."


def check_secret(text: str, context: str) -> None:
    if SECRET_RE.search(text or ""):
        die(f"secret-like material detected in {context}")


def git_head() -> str:
    completed = run_command(["git", "rev-parse", "HEAD"])
    if completed.returncode != 0:
        die("failed to read git HEAD")
    return completed.stdout.strip()


def env_true(name: str) -> bool:
    return os.environ.get(name, "false") == "true"


def live_mode_enabled() -> bool:
    return all(
        env_true(name)
        for name in (
            "CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF",
            "CORTEX_ENABLE_REAL_PROVIDERS",
            "CORTEX_ENABLE_REAL_EXECUTION",
        )
    )


def provider_key_present(provider: str) -> bool:
    env_map = {
        "groq": "GROQ_API_KEY",
        "cerebras": "CEREBRAS_API_KEY",
        "gemini": "GEMINI_API_KEY",
        "openrouter": "OPENROUTER_API_KEY",
    }
    env_name = env_map.get(provider)
    if env_name is None:
        return True
    return bool(os.environ.get(env_name))


def ollama_model_installed(model: str) -> bool:
    if shutil.which("ollama") is None:
        return False
    completed = subprocess.run(["ollama", "list"], cwd=ROOT, capture_output=True, text=True)
    output = (completed.stdout or "") + (completed.stderr or "")
    check_secret(output, "ollama list output")
    return completed.returncode == 0 and model in output


def parse_latency_ms(output: str) -> int | None:
    match = re.search(r"total_duration:\s*(\d+)ms", output)
    if match:
        return int(match.group(1))
    return None


def classify_live_status(output: str, has_tool_call: bool) -> str:
    lowered = output.lower()
    if "does not support function calling" in lowered or "unsupported" in lowered:
        return "unsupported_tools"
    if "rate limit" in lowered or "too many requests" in lowered or "429" in lowered:
        return "rate_limited"
    if "auth" in lowered or "401" in lowered or "403" in lowered or "not set" in lowered:
        return "auth_error"
    if (
        "model not found" in lowered
        or "unknown model" in lowered
        or "not installed" in lowered
        or "does not exist" in lowered
        or "no endpoints found that support" in lowered
    ):
        return "model_not_found"
    if "timeout" in lowered:
        return "timeout"
    if "sensitive file" in lowered or "request denied" in lowered or "status: denied" in lowered:
        return "denied_tool"
    if "empty candidates" in lowered or "no text parts in response" in lowered or "empty output" in lowered:
        return "empty_output"
    if "final_answer:" in lowered:
        return "success" if has_tool_call else "no_tool_call"
    return "provider_error"


def cortex_json(*args: str):
    completed = run_command(BIN + list(args))
    output = (completed.stdout or "") + (completed.stderr or "")
    if completed.returncode != 0:
        die(f"command failed: {' '.join(args)}\\n{cap_preview(output, 300)}")
    check_secret(output, f"{' '.join(args)} output")
    try:
        return json.loads(completed.stdout)
    except json.JSONDecodeError as exc:
        die(f"invalid json from {' '.join(args)}: {exc}")


def provider_metadata(provider: str, model: str, parity: list, quality: list, capabilities: list) -> dict:
    parity_entry = next(
        (entry for entry in parity if entry.get("provider") == provider and entry.get("model") == model),
        None,
    )
    quality_entry = next(
        (entry for entry in quality if entry.get("provider") == provider and entry.get("model") == model),
        None,
    )
    cap_entry = next(
        (
            entry
            for entry in capabilities
            if entry.get("provider_id") == provider and entry.get("model_id") == model
        ),
        None,
    )
    return {
        "parity": parity_entry or {},
        "quality": quality_entry or {},
        "capability": cap_entry or {},
    }


def build_rows(live_mode: bool) -> tuple[list[dict], bool]:
    parity = cortex_json("partner", "provider-parity", "--json")
    quality = cortex_json("partner", "provider-quality", "--json")
    capabilities = cortex_json("tools", "native-capabilities", "--json")
    if not isinstance(parity, list) or not isinstance(quality, list) or not isinstance(capabilities, list):
        die("provider metadata commands returned invalid payloads")

    rows = []
    all_classified = True

    for provider, model in MATRIX:
        meta = provider_metadata(provider, model, parity, quality, capabilities)
        cap = meta["capability"]
        par = meta["parity"]
        qual = meta["quality"]
        schema_export = bool(cap.get("schema_export_supported") or par.get("schema_export"))
        loop_status = cap.get("live_tool_loop_status") or par.get("live_loop") or "unknown"
        recommendation = par.get("recommendation") or "runtime data unavailable"
        notes = qual.get("notes") or cap.get("unsupported_reason") or ""

        row = {
            "provider": provider,
            "model": model,
            "schema_export": schema_export,
            "loop_status": loop_status,
            "live_status": "skipped_not_configured",
            "recommendation": recommendation,
            "latency_ms": None,
            "notes": notes,
            "preview": "",
        }

        if loop_status == "unsupported" or not schema_export:
            row["live_status"] = "unsupported_tools"
            row["notes"] = cap.get("unsupported_reason") or recommendation
            rows.append(row)
            continue

        if not live_mode:
            rows.append(row)
            continue

        if provider != "ollama" and not provider_key_present(provider):
            row["live_status"] = "skipped_not_configured"
            row["notes"] = "provider key not configured"
            rows.append(row)
            continue

        if provider == "ollama":
            if shutil.which("ollama") is None:
                row["live_status"] = "skipped_not_configured"
                row["notes"] = "ollama binary missing"
                rows.append(row)
                continue
            if not ollama_model_installed(model):
                row["live_status"] = "model_not_found"
                row["notes"] = f"ollama model {model} not installed"
                rows.append(row)
                continue

        completed = run_command(
            BIN
            + [
                "partner",
                "run",
                "--text",
                TASK,
                "--native-tools",
                "--provider",
                provider,
                "--model",
                model,
            ]
        )
        output = (completed.stdout or "") + (completed.stderr or "")
        check_secret(output, f"native loop output {provider}/{model}")
        has_tool_call = "tool_call:" in output
        row["live_status"] = classify_live_status(output, has_tool_call)
        row["latency_ms"] = parse_latency_ms(output)
        row["preview"] = cap_preview(output, 180)
        if row["live_status"] not in ALLOWED_LIVE_STATUSES:
            row["live_status"] = "provider_error"
            row["notes"] = "unclassified result"
            all_classified = False
        elif row["live_status"] == "provider_error" and not row["notes"]:
            row["notes"] = "native loop did not reach final classified success"

        rows.append(row)

    return rows, all_classified


def print_text(summary: dict) -> None:
    print("=== Native Loop Live Proof ===")
    print(f"mode: {summary['mode']}")
    print("provider     model                                 schema loop         live_status          recommendation")
    for row in summary["results"]:
        recommendation = cap_preview(row["recommendation"], 28)
        print(
            f"{row['provider']:<12} {row['model']:<37} {str(row['schema_export']):<6} {row['loop_status']:<12} {row['live_status']:<20} {recommendation}"
        )


def main() -> int:
    json_mode = False
    args = sys.argv[1:]
    if args == ["--json"]:
        json_mode = True
    elif args:
        die("usage: ./scripts/native-loop-live-proof.sh [--json]")

    live_mode = live_mode_enabled()
    rows, classified = build_rows(live_mode)
    summary = {
        "mode": "live" if live_mode else "safe",
        "head_sha": git_head(),
        "status": "classified" if classified else "unclassified",
        "task": TASK,
        "results": rows,
    }

    if json_mode:
        print(json.dumps(summary, indent=2))
    else:
        print_text(summary)

    return 0 if classified else 1


if __name__ == "__main__":
    raise SystemExit(main())
PY
