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
BIN = ["cargo", "run", "--quiet", "--bin", "cortex", "--"]
SECRET_RE = re.compile(
    r"(sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|BEGIN [A-Z ]*PRIVATE KEY|OPENROUTER_API_KEY=|GROQ_API_KEY=|GEMINI_API_KEY=|CEREBRAS_API_KEY=)"
)
MATRIX_MODELS = [
    ("ollama", "qwen3.5:4b"),
    ("groq", "llama-3.3-70b-versatile"),
    ("cerebras", "gpt-oss-120b"),
    ("gemini", "gemini-2.5-flash-lite"),
    ("openrouter", "meta-llama/llama-3.2-3b-instruct:free"),
    ("gemini", "gemini-2.0-flash-lite"),
    ("openrouter", "openrouter/free"),
    ("cerebras", "llama3.1-8b"),
]


def die(message: str) -> None:
    print(message, file=sys.stderr)
    raise SystemExit(1)


def run_command(args: list[str], env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        args,
        cwd=ROOT,
        capture_output=True,
        text=True,
        env=env,
    )


def cap_preview(text: str, limit: int) -> str:
    compact = " ".join(text.split())
    if len(compact) <= limit:
        return compact
    return compact[: limit - 3] + "..."


def check_secret(text: str, context: str) -> None:
    if SECRET_RE.search(text or ""):
        die(f"secret-like material detected in {context}")


def cortex_json(*args: str):
    completed = run_command(BIN + list(args))
    output = (completed.stdout or "") + (completed.stderr or "")
    if completed.returncode != 0:
        die(f"command failed: {' '.join(args)}\n{cap_preview(output, 300)}")
    check_secret(output, f"{' '.join(args)} output")
    try:
        return json.loads(completed.stdout)
    except json.JSONDecodeError as exc:
        die(f"invalid json from {' '.join(args)}: {exc}")


def cortex_text(*args: str) -> str:
    completed = run_command(BIN + list(args))
    output = (completed.stdout or "") + (completed.stderr or "")
    if completed.returncode != 0:
        die(f"command failed: {' '.join(args)}\n{cap_preview(output, 300)}")
    check_secret(output, f"{' '.join(args)} output")
    return completed.stdout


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
            "CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD",
            "CORTEX_ENABLE_REAL_PROVIDERS",
            "CORTEX_ENABLE_REAL_EXECUTION",
        )
    )


def matrix_entry(provider: str, model: str, parity: list, quality: list, capabilities: list) -> dict:
    parity_entry = next(
        (entry for entry in parity if entry.get("provider") == provider and entry.get("model") == model),
        {},
    )
    quality_entry = next(
        (entry for entry in quality if entry.get("provider") == provider and entry.get("model") == model),
        {},
    )
    capability_entry = next(
        (
            entry
            for entry in capabilities
            if entry.get("provider_id") == provider and entry.get("model_id") == model
        ),
        {},
    )
    return {
        "provider": provider,
        "model": model,
        "schema_export": capability_entry.get("schema_export_supported", parity_entry.get("schema_export")),
        "loop_status": capability_entry.get("live_tool_loop_status", parity_entry.get("live_loop", "unknown")),
        "supported_tool_count": capability_entry.get("supported_tool_count", 0),
        "unsupported_reason": capability_entry.get("unsupported_reason"),
        "quality": quality_entry.get("quality", parity_entry.get("quality", "unknown")),
        "recommendation": parity_entry.get("recommendation", "runtime data unavailable"),
        "notes": quality_entry.get("notes", ""),
    }


def build_summary() -> dict:
    capabilities = cortex_json("tools", "native-capabilities", "--json")
    parity = cortex_json("partner", "provider-parity", "--json")
    quality = cortex_json("partner", "provider-quality", "--json")
    if not isinstance(capabilities, list) or not isinstance(parity, list) or not isinstance(quality, list):
        die("matrix sources returned invalid payloads")

    gemini_schema = cortex_text(
        "tools",
        "native-schema",
        "--provider",
        "gemini",
        "--model",
        "gemini-2.5-flash-lite",
    )
    matrix = [matrix_entry(provider, model, parity, quality, capabilities) for provider, model in MATRIX_MODELS]

    def find(provider: str, model: str) -> dict:
        entry = next((entry for entry in matrix if entry["provider"] == provider and entry["model"] == model), None)
        if entry is None:
            die(f"matrix entry missing for {provider}/{model}")
        return entry

    assertions = []

    def record(name: str, passed: bool, detail: str) -> None:
        assertions.append({"name": name, "status": "pass" if passed else "fail", "detail": detail})
        if not passed:
            raise AssertionError(f"{name}: {detail}")

    try:
        ollama = find("ollama", "qwen3.5:4b")
        record(
            "ollama native loop implemented",
            ollama["loop_status"] == "implemented" and bool(ollama["schema_export"]),
            f"loop={ollama['loop_status']} schema_export={ollama['schema_export']}",
        )

        for provider, model in (
            ("groq", "llama-3.3-70b-versatile"),
            ("cerebras", "gpt-oss-120b"),
            ("openrouter", "meta-llama/llama-3.2-3b-instruct:free"),
        ):
            entry = find(provider, model)
            record(
                f"{provider} schema export available",
                bool(entry["schema_export"]) and entry["loop_status"] == "implemented",
                f"loop={entry['loop_status']} schema_export={entry['schema_export']}",
            )

        gemini_25 = find("gemini", "gemini-2.5-flash-lite")
        record(
            "gemini 2.5 function declarations exist",
            bool(gemini_25["schema_export"]) and "functionDeclarations" in gemini_schema,
            f"schema_export={gemini_25['schema_export']}",
        )

        gemini_20 = find("gemini", "gemini-2.0-flash-lite")
        record(
            "gemini 2.0 unsupported tools",
            gemini_20["loop_status"] == "unsupported" and gemini_20["quality"] == "unsupported_tools",
            f"loop={gemini_20['loop_status']} quality={gemini_20['quality']}",
        )

        openrouter_free = find("openrouter", "openrouter/free")
        record(
            "openrouter free not recommended for tool workflows",
            openrouter_free["quality"] == "empty_output" and "named model" in openrouter_free["recommendation"],
            f"quality={openrouter_free['quality']} recommendation={openrouter_free['recommendation']}",
        )

        cerebras_deprecated = find("cerebras", "llama3.1-8b")
        record(
            "deprecated cerebras model not recommended for tool workflows",
            cerebras_deprecated["quality"] == "deprecated" and "deprecated" in cerebras_deprecated["recommendation"],
            f"quality={cerebras_deprecated['quality']} recommendation={cerebras_deprecated['recommendation']}",
        )
    except AssertionError as exc:
        die(str(exc))

    summary = {
        "mode": "safe",
        "head_sha": git_head(),
        "status": "pass",
        "assertions": assertions,
        "matrix": matrix,
        "live_results": [],
    }

    if live_mode_enabled():
        env = os.environ.copy()
        env["CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD"] = "true"
        completed = run_command([
            "./scripts/live-partner-workflow-dogfood.sh",
            "--json",
        ], env=env)
        output = (completed.stdout or "") + (completed.stderr or "")
        check_secret(output, "live partner workflow dogfood output")
        if completed.returncode != 0:
            die(f"live partner workflow dogfood failed: {cap_preview(output, 300)}")
        try:
            live_summary = json.loads(completed.stdout)
        except json.JSONDecodeError as exc:
            die(f"invalid live workflow json: {exc}")
        summary["mode"] = "live"
        summary["live_results"] = live_summary.get("results", [])

    return summary


def print_text(summary: dict) -> None:
    print("=== Provider Loop Matrix Proof ===")
    print(f"mode: {summary['mode']}")
    print("provider     model                                 loop         schema quality            recommendation")
    for row in summary["matrix"]:
        recommendation = cap_preview(row["recommendation"], 28)
        print(
            f"{row['provider']:<12} {row['model']:<37} {row['loop_status']:<12} {str(row['schema_export']):<6} {row['quality']:<18} {recommendation}"
        )
    print("")
    for assertion in summary["assertions"]:
        print(f"  {assertion['status'].upper()}: {assertion['name']} ({assertion['detail']})")
    if summary["live_results"]:
        print("")
        print("live results:")
        for row in summary["live_results"]:
            print(
                f"  {row['provider']}/{row['model']} -> {row['status']} ({row['native_loop_status']}, {row['tool_support']})"
            )


def main() -> int:
    json_mode = False
    args = sys.argv[1:]
    if args == ["--json"]:
        json_mode = True
    elif args:
        die("usage: ./scripts/provider-loop-matrix-proof.sh [--json]")

    summary = build_summary()
    if json_mode:
        print(json.dumps(summary, indent=2))
    else:
        print_text(summary)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
PY