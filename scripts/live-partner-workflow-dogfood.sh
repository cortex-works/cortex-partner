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

USE_CASES = [
    "repo_summary",
    "diff_triage",
    "bug_investigation_readonly",
    "failing_test_triage",
    "code_search_and_explain",
    "provider_health_report",
    "release_readiness_check",
    "docs_consistency_check",
    "dependency_surface_review",
    "mcp_tool_audit",
]
TOOL_IDS = [
    "project.files.list",
    "project.files.read",
    "project.search_text",
    "project.git.status",
    "project.git.diff_summary",
    "cortex.provider.health",
]
LIVE_TASK = os.environ.get(
    "CORTEX_LIVE_PARTNER_DOGFOOD_TASK",
    "Use project.git.status, then summarize the repository state in one short sentence.",
)
SECRET_RE = re.compile(
    r"(sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|OPENROUTER_API_KEY=['\"]?sk-[A-Za-z0-9_-]{16,}|GROQ_API_KEY=['\"]?gsk_[A-Za-z0-9]{16,}|GEMINI_API_KEY=['\"]?AIza[0-9A-Za-z_-]{16,}|CEREBRAS_API_KEY=['\"]?csk_[A-Za-z0-9]{16,})"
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
PROVIDER_MATRIX = [
    ("ollama", "qwen3.5:4b"),
    ("groq", "llama-3.3-70b-versatile"),
    ("cerebras", "gpt-oss-120b"),
    ("gemini", "gemini-2.5-flash-lite"),
    ("openrouter", "meta-llama/llama-3.2-3b-instruct:free"),
    ("gemini", "gemini-2.0-flash-lite"),
]
ROOT = Path.cwd()
BIN = ["cargo", "run", "--quiet", "--bin", "cortex", "--"]


def die(message: str) -> None:
    print(message, file=sys.stderr)
    raise SystemExit(1)


def run_command(args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        args,
        cwd=ROOT,
        capture_output=True,
        text=True,
    )


def cortex_json(*args: str) -> object:
    completed = run_command(BIN + list(args))
    output = (completed.stdout or "") + (completed.stderr or "")
    if completed.returncode != 0:
        die(f"command failed: {' '.join(args)}\n{cap_preview(output, 300)}")
    check_secret_leak(output, f"{' '.join(args)} output")
    try:
        return json.loads(completed.stdout)
    except json.JSONDecodeError as exc:
        die(f"invalid json from {' '.join(args)}: {exc}")


def cortex_text(*args: str) -> str:
    completed = run_command(BIN + list(args))
    output = (completed.stdout or "") + (completed.stderr or "")
    if completed.returncode != 0:
        die(f"command failed: {' '.join(args)}\n{cap_preview(output, 300)}")
    check_secret_leak(output, f"{' '.join(args)} output")
    return completed.stdout


def cap_preview(text: str, limit: int) -> str:
    compact = " ".join(text.split())
    if len(compact) <= limit:
        return compact
    return compact[: limit - 3] + "..."


def check_secret_leak(text: str, context: str) -> None:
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
            "CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD",
            "CORTEX_ENABLE_REAL_PROVIDERS",
            "CORTEX_ENABLE_REAL_EXECUTION",
        )
    )


def validate_workflow_entry(entry: dict) -> None:
    required = ["use_case", "status", "final_summary", "safety_status"]
    for key in required:
        if not entry.get(key):
            die(f"workflow entry missing {key} for {entry.get('use_case', 'unknown')}")
    if not (entry.get("tools_selected") or entry.get("fallback_used") is not None):
        die(f"workflow entry missing tool selection data for {entry['use_case']}")
    if entry.get("tools_executed") is None and not entry.get("fallback_used"):
        die(f"workflow entry missing tools_executed for {entry['use_case']}")


def safe_summary() -> tuple[dict, int]:
    workflow = cortex_json("partner", "workflow", "--all", "--mock-tools", "--json")
    if not isinstance(workflow, list) or len(workflow) != len(USE_CASES):
        die("partner workflow json did not return all 8 use cases")

    by_case = {}
    for entry in workflow:
        if not isinstance(entry, dict):
            die("partner workflow json entry is not an object")
        validate_workflow_entry(entry)
        by_case[entry["use_case"]] = entry

    catalog_output = cortex_text("tools", "catalog")
    for tool_id in TOOL_IDS:
        if tool_id not in catalog_output:
            die(f"tool catalog missing {tool_id}")
    if catalog_output.count("readonly") < len(TOOL_IDS):
        die("tool catalog is missing readonly markers")

    use_case_rows = []
    aggregated_outputs = [catalog_output, json.dumps(workflow)]
    for use_case in USE_CASES:
        if use_case not in by_case:
            die(f"partner workflow missing use case {use_case}")
        auto = cortex_json("partner", "auto-select", "--use-case", use_case, "--json")
        hybrid = cortex_json("partner", "hybrid-plan", "--use-case", use_case, "--json")
        recommend = cortex_json(
            "partner", "recommend-provider", "--use-case", use_case, "--json"
        )
        if auto.get("mode") != "auto" or auto.get("use_case") != use_case:
            die(f"auto-select returned unexpected payload for {use_case}")
        if not auto.get("selected_provider") or not auto.get("selected_model"):
            die(f"auto-select missing provider/model for {use_case}")
        if hybrid.get("mode") != "hybrid" or hybrid.get("use_case") != use_case:
            die(f"hybrid-plan returned unexpected payload for {use_case}")
        if not isinstance(hybrid.get("selected_tools"), list):
            die(f"hybrid-plan missing selected_tools for {use_case}")
        if not recommend.get("primary") or not recommend.get("fallback"):
            die(f"recommend-provider missing primary/fallback for {use_case}")
        aggregated_outputs.extend(
            [json.dumps(auto), json.dumps(hybrid), json.dumps(recommend)]
        )
        use_case_rows.append(
            {
                "use_case": use_case,
                "workflow": "pass",
                "auto": "pass",
                "hybrid": "pass",
                "recommendation": "pass",
                "selected_provider": auto["selected_provider"],
                "selected_model": auto["selected_model"],
                "strategy": hybrid.get("strategy"),
                "primary": recommend.get("primary"),
                "fallback": recommend.get("fallback"),
            }
        )

    combined = "\n".join(aggregated_outputs)
    check_secret_leak(combined, "safe mode summary")

    summary = {
        "mode": "safe",
        "head_sha": git_head(),
        "status": "pass",
        "use_cases": use_case_rows,
        "dynamic_tool_catalog": {
            "status": "pass",
            "tool_count": len(TOOL_IDS),
            "tools": TOOL_IDS,
        },
        "secrets": "pass",
    }
    return summary, 0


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
    completed = subprocess.run(
        ["ollama", "list"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    output = (completed.stdout or "") + (completed.stderr or "")
    check_secret_leak(output, "ollama list output")
    return completed.returncode == 0 and model in output


def classify_live_status(output: str, has_tool_call: bool) -> str:
    lowered = output.lower()
    if "does not support function calling" in lowered or "unsupported" in lowered:
        return "unsupported_tools"
    if "rate limit" in lowered or "too many requests" in lowered or "429" in lowered:
        return "rate_limited"
    if (
        "auth" in lowered
        or "unauthorized" in lowered
        or "forbidden" in lowered
        or "401" in lowered
        or "403" in lowered
        or "not set" in lowered
    ):
        return "auth_error"
    if (
        "model not found" in lowered
        or "unknown model" in lowered
        or "not installed" in lowered
        or "does not exist or you do not have access" in lowered
        or "no endpoints found that support" in lowered
        or "http 404" in lowered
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


def parse_latency_ms(output: str) -> int | None:
    match = re.search(r"total_duration:\s*(\d+)ms", output)
    if match:
        return int(match.group(1))
    return None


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


def run_live_summary() -> tuple[dict, int]:
    parity = cortex_json("partner", "provider-parity", "--json")
    quality = cortex_json("partner", "provider-quality", "--json")
    capabilities = cortex_json("tools", "native-capabilities", "--json")
    if not isinstance(parity, list) or not isinstance(quality, list) or not isinstance(capabilities, list):
        die("provider metadata commands returned invalid payloads")

    results = []
    combined_outputs = []
    all_classified = True

    for provider, model in PROVIDER_MATRIX:
        meta = provider_metadata(provider, model, parity, quality, capabilities)
        cap = meta["capability"]
        par = meta["parity"]
        qual = meta["quality"]
        native_loop_status = cap.get("live_tool_loop_status") or par.get("live_loop") or "unknown"
        tool_support = (
            "supported"
            if cap.get("schema_export_supported") or par.get("schema_export")
            else "unsupported"
        )
        recommendation = par.get("recommendation") or "runtime data unavailable"
        notes = qual.get("notes") or cap.get("unsupported_reason") or ""
        entry = {
            "provider": provider,
            "model": model,
            "status": None,
            "native_loop_status": native_loop_status,
            "tool_support": tool_support,
            "recommendation": recommendation,
            "latency_ms": None,
            "notes": notes,
            "preview": "",
        }

        if native_loop_status == "unsupported" or tool_support == "unsupported":
            entry["status"] = "unsupported_tools"
            entry["notes"] = cap.get("unsupported_reason") or recommendation
            results.append(entry)
            continue

        if provider != "ollama" and not provider_key_present(provider):
            entry["status"] = "skipped_not_configured"
            entry["notes"] = "provider key not configured"
            results.append(entry)
            continue

        if provider == "ollama":
            if shutil.which("ollama") is None:
                entry["status"] = "skipped_not_configured"
                entry["notes"] = "ollama binary missing"
                results.append(entry)
                continue
            if not ollama_model_installed(model):
                entry["status"] = "model_not_found"
                entry["notes"] = f"ollama model {model} not installed"
                results.append(entry)
                continue

        completed = run_command(
            BIN
            + [
                "partner",
                "run",
                "--text",
                LIVE_TASK,
                "--native-tools",
                "--provider",
                provider,
                "--model",
                model,
            ]
        )
        output = (completed.stdout or "") + (completed.stderr or "")
        check_secret_leak(output, f"live provider output {provider}/{model}")
        combined_outputs.append(output)
        has_tool_call = "tool_call:" in output
        entry["latency_ms"] = parse_latency_ms(output)
        entry["status"] = classify_live_status(output, has_tool_call)
        entry["preview"] = cap_preview(output, 180)
        if entry["status"] == "success" and not has_tool_call:
            entry["status"] = "no_tool_call"
        if entry["status"] not in ALLOWED_LIVE_STATUSES:
            all_classified = False
            entry["status"] = "provider_error"
            entry["notes"] = "unclassified result"
        elif entry["status"] == "provider_error" and not entry["notes"]:
            entry["notes"] = "native loop did not reach final classified success"
        results.append(entry)

    combined = "\n".join(combined_outputs)
    check_secret_leak(combined, "live mode summary")
    if any(entry["status"] not in ALLOWED_LIVE_STATUSES for entry in results):
        all_classified = False

    summary = {
        "mode": "live",
        "head_sha": git_head(),
        "status": "classified" if all_classified else "unclassified",
        "live_provider_dogfood": "yes",
        "results": results,
    }
    return summary, 0 if all_classified else 1


def print_safe(summary: dict) -> None:
    print("=== Live Partner Workflow Dogfood ===")
    print("mode: safe")
    print("use_case                workflow auto   hybrid recommend provider/model")
    for row in summary["use_cases"]:
        provider_model = f"{row['selected_provider']}/{row['selected_model']}"
        print(
            f"{row['use_case']:<23} {row['workflow']:<8} {row['auto']:<6} {row['hybrid']:<6} {row['recommendation']:<9} {provider_model}"
        )
    print(
        f"dynamic_tool_catalog    {summary['dynamic_tool_catalog']['status']} ({summary['dynamic_tool_catalog']['tool_count']} tools)"
    )
    print("secrets                 pass")


def print_live(summary: dict) -> None:
    print("=== Live Partner Workflow Dogfood ===")
    print("mode: live")
    print("provider     model                                 status               loop         tools       latency notes")
    for row in summary["results"]:
        latency = str(row["latency_ms"]) if row["latency_ms"] is not None else "-"
        note = cap_preview(row.get("notes") or row.get("preview") or "", 40)
        print(
            f"{row['provider']:<12} {row['model']:<37} {row['status']:<20} {row['native_loop_status']:<12} {row['tool_support']:<11} {latency:<7} {note}"
        )


def main() -> int:
    json_mode = False
    args = sys.argv[1:]
    if args == ["--json"]:
        json_mode = True
    elif args:
        die("usage: ./scripts/live-partner-workflow-dogfood.sh [--json]")

    if live_mode_enabled():
        summary, exit_code = run_live_summary()
        if json_mode:
            print(json.dumps(summary, indent=2))
        else:
            print_live(summary)
        return exit_code

    summary, exit_code = safe_summary()
    if json_mode:
        print(json.dumps(summary, indent=2))
    else:
        print_safe(summary)
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
PY
*** Add File: /Users/hero/Documents/GitHub/cortex-partner/scripts/native-loop-live-proof.sh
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
LIVE_TASK = os.environ.get(
    "CORTEX_NATIVE_LOOP_LIVE_TASK",
    "Use project.git.status, then summarize repository state in one short sentence.",
)
MATRIX_MODELS = [
    ("ollama", "qwen3.5:4b"),
    ("groq", "llama-3.3-70b-versatile"),
    ("cerebras", "gpt-oss-120b"),
    ("gemini", "gemini-2.5-flash-lite"),
    ("openrouter", "meta-llama/llama-3.2-3b-instruct:free"),
    ("gemini", "gemini-2.0-flash-lite"),
    ("openrouter", "openrouter/free"),
]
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
    "not_run",
}
SECRET_RE = re.compile(
    r"(sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----|OPENROUTER_API_KEY=['\"]?sk-[A-Za-z0-9_-]{16,}|GROQ_API_KEY=['\"]?gsk_[A-Za-z0-9]{16,}|GEMINI_API_KEY=['\"]?AIza[0-9A-Za-z_-]{16,}|CEREBRAS_API_KEY=['\"]?csk_[A-Za-z0-9]{16,})"
)


def die(message: str) -> None:
    print(message, file=sys.stderr)
    raise SystemExit(1)


def run_command(args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True)


def check_secret(text: str, context: str) -> None:
    if SECRET_RE.search(text or ""):
        die(f"secret-like material detected in {context}")


def git_head() -> str:
    completed = run_command(["git", "rev-parse", "HEAD"])
    if completed.returncode != 0:
        die("failed to read git HEAD")
    return completed.stdout.strip()


def cap_preview(text: str, limit: int) -> str:
    compact = " ".join((text or "").split())
    if len(compact) <= limit:
        return compact
    return compact[: limit - 3] + "..."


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
    completed = run_command(["ollama", "list"])
    output = (completed.stdout or "") + (completed.stderr or "")
    check_secret(output, "ollama list output")
    return completed.returncode == 0 and model in output


def classify_live_status(output: str, has_tool_call: bool) -> str:
    lowered = output.lower()
    if "does not support function calling" in lowered or "unsupported_tools" in lowered:
        return "unsupported_tools"
    if "rate limited" in lowered or "rate limit" in lowered or "too many requests" in lowered or "429" in lowered:
        return "rate_limited"
    if (
        "auth" in lowered
        or "unauthorized" in lowered
        or "forbidden" in lowered
        or "401" in lowered
        or "403" in lowered
        or "not set" in lowered
    ):
        return "auth_error"
    if (
        "model not found" in lowered
        or "unknown model" in lowered
        or "not installed" in lowered
        or "does not exist or you do not have access" in lowered
        or "no endpoints found that support" in lowered
        or "http 404" in lowered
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


def parse_latency_ms(output: str) -> int | None:
    match = re.search(r"total_duration:\s*(\d+)ms", output)
    if match:
        return int(match.group(1))
    return None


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
        "schema_export": bool(
            capability_entry.get("schema_export_supported", parity_entry.get("schema_export"))
        ),
        "loop_status": capability_entry.get("live_tool_loop_status", parity_entry.get("live_loop", "unknown")),
        "live_status": "not_run",
        "recommendation": parity_entry.get("recommendation", "runtime data unavailable"),
        "notes": quality_entry.get("notes", capability_entry.get("unsupported_reason", "")),
        "latency_ms": None,
        "preview": "",
    }


def build_matrix() -> list[dict]:
    capabilities = cortex_json("tools", "native-capabilities", "--json")
    parity = cortex_json("partner", "provider-parity", "--json")
    quality = cortex_json("partner", "provider-quality", "--json")
    if not isinstance(capabilities, list) or not isinstance(parity, list) or not isinstance(quality, list):
        die("matrix sources returned invalid payloads")
    return [matrix_entry(provider, model, parity, quality, capabilities) for provider, model in MATRIX_MODELS]


def safe_summary() -> tuple[dict, int]:
    return (
        {
            "mode": "safe",
            "head_sha": git_head(),
            "status": "not_run",
            "reason": "env-gated",
            "matrix": build_matrix(),
        },
        0,
    )


def run_live_summary() -> tuple[dict, int]:
    matrix = build_matrix()
    all_classified = True
    combined_outputs = []

    for entry in matrix:
        provider = entry["provider"]
        model = entry["model"]
        if entry["loop_status"] == "unsupported" or not entry["schema_export"]:
            entry["live_status"] = "unsupported_tools"
            continue
        if provider != "ollama" and not provider_key_present(provider):
            entry["live_status"] = "skipped_not_configured"
            entry["notes"] = "provider key not configured"
            continue
        if provider == "ollama":
            if shutil.which("ollama") is None:
                entry["live_status"] = "skipped_not_configured"
                entry["notes"] = "ollama binary missing"
                continue
            if not ollama_model_installed(model):
                entry["live_status"] = "model_not_found"
                entry["notes"] = f"ollama model {model} not installed"
                continue

        completed = run_command(
            BIN
            + [
                "partner",
                "run",
                "--text",
                LIVE_TASK,
                "--native-tools",
                "--provider",
                provider,
                "--model",
                model,
            ]
        )
        output = (completed.stdout or "") + (completed.stderr or "")
        check_secret(output, f"native loop output {provider}/{model}")
        combined_outputs.append(output)
        has_tool_call = "tool_call:" in output
        entry["latency_ms"] = parse_latency_ms(output)
        entry["live_status"] = classify_live_status(output, has_tool_call)
        entry["preview"] = cap_preview(output, 180)
        if entry["live_status"] not in ALLOWED_LIVE_STATUSES:
            all_classified = False
            entry["live_status"] = "provider_error"
            entry["notes"] = "unclassified result"
        elif entry["live_status"] == "provider_error" and not entry["notes"]:
            entry["notes"] = "native loop did not reach a classified terminal result"

    check_secret("\n".join(combined_outputs), "native loop live summary")
    return (
        {
            "mode": "live",
            "head_sha": git_head(),
            "status": "classified" if all_classified else "unclassified",
            "matrix": matrix,
        },
        0 if all_classified else 1,
    )


def print_text(summary: dict) -> None:
    print("=== Native Loop Live Proof ===")
    print(f"mode: {summary['mode']}")
    if summary.get("reason"):
        print(f"reason: {summary['reason']}")
    print("provider     model                                 loop         schema live_status          recommendation")
    for row in summary["matrix"]:
        recommendation = cap_preview(row["recommendation"], 28)
        print(
            f"{row['provider']:<12} {row['model']:<37} {row['loop_status']:<12} {str(row['schema_export']):<6} {row['live_status']:<20} {recommendation}"
        )


def main() -> int:
    json_mode = False
    args = sys.argv[1:]
    if args == ["--json"]:
        json_mode = True
    elif args:
        die("usage: ./scripts/native-loop-live-proof.sh [--json]")

    if live_mode_enabled():
        summary, exit_code = run_live_summary()
    else:
        summary, exit_code = safe_summary()

    if json_mode:
        print(json.dumps(summary, indent=2))
    else:
        print_text(summary)
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
PY