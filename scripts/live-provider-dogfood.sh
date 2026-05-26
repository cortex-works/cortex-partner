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
  "CORTEX_LIVE_PROVIDER_DOGFOOD_TASK",
  "Use project.git.status, then summarize the repository state in one short sentence.",
)
PROVIDER_MATRIX = [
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
}
SECRET_RE = re.compile(
  r"(sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|BEGIN [A-Z ]*PRIVATE KEY|OPENROUTER_API_KEY=|GROQ_API_KEY=|GEMINI_API_KEY=|CEREBRAS_API_KEY=)"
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
      "CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD",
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
  if "does not currently support native tool use" in lowered or "no endpoints found that support tool use" in lowered:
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


def parse_partner_run_payload(stdout: str) -> dict | None:
  try:
    payload = json.loads(stdout)
  except json.JSONDecodeError:
    return None
  return payload if isinstance(payload, dict) else None


def classify_partner_run(output: str, payload: dict | None) -> tuple[str, bool]:
  if payload:
    tool_calls = payload.get("tool_calls") or []
    has_tool_call = bool(tool_calls)
    final_answer = (payload.get("final_answer") or "").strip()
    if payload.get("status") == "success":
      if has_tool_call and final_answer:
        return "success", has_tool_call
      if has_tool_call:
        return "empty_output", has_tool_call
      if final_answer:
        return "no_tool_call", has_tool_call
      return "empty_output", has_tool_call
  has_tool_call = "tool_call:" in output
  return classify_live_status(output, has_tool_call), has_tool_call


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


def safe_summary() -> tuple[dict, int]:
  return (
    {
      "mode": "safe",
      "head_sha": git_head(),
      "status": "not_run",
      "reason": "env-gated",
      "live_provider_dogfood": "no",
      "results": [],
    },
    0,
  )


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
    schema_export = bool(cap.get("schema_export_supported") or par.get("schema_export"))
    tool_support = "supported" if schema_export else "unsupported"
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
        "--json",
      ]
    )
    output = (completed.stdout or "") + (completed.stderr or "")
    check_secret(output, f"live provider output {provider}/{model}")
    combined_outputs.append(output)
    payload = parse_partner_run_payload(completed.stdout or "")
    entry["latency_ms"] = (
      payload.get("total_duration_ms") if payload else parse_latency_ms(output)
    )
    entry["status"], has_tool_call = classify_partner_run(output, payload)
    preview = payload.get("final_answer_preview") if payload else output
    entry["preview"] = cap_preview(preview or output, 180)
    if entry["status"] not in ALLOWED_LIVE_STATUSES:
      all_classified = False
      entry["status"] = "provider_error"
      entry["notes"] = "unclassified result"
    elif entry["status"] == "provider_error" and not entry["notes"]:
      entry["notes"] = "native loop did not reach a classified terminal result"
    results.append(entry)

  combined = "\n".join(combined_outputs)
  check_secret(combined, "live provider summary")
  summary = {
    "mode": "live",
    "head_sha": git_head(),
    "status": "classified" if all_classified else "unclassified",
    "live_provider_dogfood": "yes",
    "results": results,
  }
  return summary, 0 if all_classified else 1


def print_safe(summary: dict) -> None:
  print("=== Live Provider Dogfood ===")
  if os.environ.get("CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD") != "true":
    print("live-provider-dogfood: SKIP (set CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true to run)")
  elif os.environ.get("CORTEX_ENABLE_REAL_PROVIDERS") != "true":
    print("live-provider-dogfood: SKIP (set CORTEX_ENABLE_REAL_PROVIDERS=true)")
  else:
    print("live-provider-dogfood: SKIP (set CORTEX_ENABLE_REAL_EXECUTION=true)")


def print_live(summary: dict) -> None:
  print("=== Live Provider Dogfood ===")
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
    die("usage: ./scripts/live-provider-dogfood.sh [--json]")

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