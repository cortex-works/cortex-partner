#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

export CORTEX_PROOF_HEALTH_SUMMARY_SCRIPT="$0"

exec python3 - "$@" <<'PY'
import json
import os
import subprocess
import sys

ROOT = os.getcwd()


class ArgError(Exception):
    pass


def parse_args(argv):
    json_output = False
    full_mode = False
    self_test = False
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg == "--json":
            json_output = True
        elif arg == "--full":
            full_mode = True
        elif arg == "--self-test":
            self_test = True
        else:
            raise ArgError(f"unknown option: {arg}")
        index += 1
    return json_output, full_mode, self_test


def run_command(args, cwd=ROOT):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True)


def fake_result(full_mode):
    result = {
        "status": "pass",
        "fast_checks_passed": True,
        "full_checks_passed": True if full_mode else None,
        "release_mode_blocked_by_default": True,
        "live_providers_called": False,
        "published_release_verifier_status": "pass",
        "fast_check_results": {
            "normal_proof_meta_audit_self_test": "pass",
            "live_provider_rc_checklist": "pass",
            "release_mode_approval_check": "pass",
            "verify_published_release": "pass",
        },
        "full_check_results": {
            "normal_verify_fast": "pass",
            "dashboard_partner_api_proof": "pass",
            "dashboard_snapshot_api_proof": "pass",
            "mcp_resource_read_proof": "pass",
            "compact_snapshot_store_proof": "pass",
            "token_optimization_proof": "pass",
            "partner_context_budget_proof": "pass",
            "apps_web_typecheck": "pass",
        }
        if full_mode
        else {},
        "recommended_next_action": "normal mode looks healthy; use ./scripts/package-code-review-bundle.sh for changed-files review"
        if full_mode
        else "run ./scripts/proof-health-summary.sh --full for the heavier normal-mode proof set",
    }
    return result


def parse_json_output(completed):
    if completed.returncode != 0:
        return None
    try:
        return json.loads(completed.stdout)
    except json.JSONDecodeError:
        return None


def run_fast_checks():
    results = {}
    live_providers_called = False
    release_mode_blocked = False
    published_release_verifier_status = "missing"

    completed = run_command(["./scripts/normal-proof-meta-audit.sh", "--self-test"])
    results["normal_proof_meta_audit_self_test"] = "pass" if completed.returncode == 0 else "fail"

    completed = run_command(["./scripts/live-provider-rc-checklist.sh", "--json"])
    live_payload = parse_json_output(completed)
    live_ok = bool(live_payload) and live_payload.get("providers_not_called") is True
    results["live_provider_rc_checklist"] = "pass" if live_ok else "fail"
    if live_payload:
        live_providers_called = not bool(live_payload.get("providers_not_called"))

    completed = run_command(["./scripts/release-mode-approval-check.sh", "--json"])
    release_payload = parse_json_output(completed)
    release_mode_blocked = bool(release_payload) and release_payload.get("status") == "blocked"
    results["release_mode_approval_check"] = "pass" if release_mode_blocked else "fail"

    if os.path.exists(os.path.join(ROOT, "scripts", "verify-published-release.sh")):
        completed = run_command(["./scripts/verify-published-release.sh", "--json"])
        verify_payload = parse_json_output(completed)
        verifier_ok = bool(verify_payload) and verify_payload.get("status") == "pass"
        results["verify_published_release"] = "pass" if verifier_ok else "fail"
        if verify_payload:
            published_release_verifier_status = str(verify_payload.get("status", "fail"))
    else:
        results["verify_published_release"] = "skip"

    fast_pass = all(value in {"pass", "skip"} for value in results.values())
    return {
        "fast_checks_passed": fast_pass,
        "release_mode_blocked_by_default": release_mode_blocked,
        "live_providers_called": live_providers_called,
        "published_release_verifier_status": published_release_verifier_status,
        "fast_check_results": results,
    }


def run_full_checks():
    commands = [
        ("normal_verify_fast", ["./scripts/normal-verify.sh", "--fast", "--serial-rust"], ROOT),
        (
            "dashboard_partner_api_proof",
            ["./scripts/dashboard-partner-api-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "dashboard_snapshot_api_proof",
            ["./scripts/dashboard-snapshot-api-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "mcp_resource_read_proof",
            ["./scripts/mcp-resource-read-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "compact_snapshot_store_proof",
            ["./scripts/compact-snapshot-store-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "token_optimization_proof",
            ["./scripts/token-optimization-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        (
            "partner_context_budget_proof",
            ["./scripts/partner-context-budget-proof.sh"],
            ROOT,
            {"CORTEX_BIN": "target/debug/cortex"},
        ),
        ("apps_web_typecheck", ["npm", "run", "typecheck"], os.path.join(ROOT, "apps", "web")),
    ]
    results = {}
    for item in commands:
        name = item[0]
        args = item[1]
        cwd = item[2]
        extra_env = item[3] if len(item) > 3 else {}
        env = os.environ.copy()
        env.update(extra_env)
        completed = subprocess.run(args, cwd=cwd, capture_output=True, text=True, env=env)
        results[name] = "pass" if completed.returncode == 0 else "fail"
        if completed.returncode != 0:
            return False, results
    return True, results


def build_result(full_mode):
    if os.environ.get("CORTEX_PROOF_HEALTH_SUMMARY_SELF_TEST_MODE") == "true":
        return fake_result(full_mode)

    fast = run_fast_checks()
    result = {
        "status": "pass",
        "fast_checks_passed": fast["fast_checks_passed"],
        "full_checks_passed": None,
        "release_mode_blocked_by_default": fast["release_mode_blocked_by_default"],
        "live_providers_called": fast["live_providers_called"],
        "published_release_verifier_status": fast["published_release_verifier_status"],
        "fast_check_results": fast["fast_check_results"],
        "full_check_results": {},
        "recommended_next_action": "run ./scripts/proof-health-summary.sh --full for the heavier normal-mode proof set",
    }

    if not fast["fast_checks_passed"] or not fast["release_mode_blocked_by_default"] or fast["live_providers_called"]:
        result["status"] = "fail"
        result["recommended_next_action"] = "fix failing fast checks before broader verification"

    if full_mode:
        full_pass, full_results = run_full_checks()
        result["full_checks_passed"] = full_pass
        result["full_check_results"] = full_results
        if not full_pass:
            result["status"] = "fail"
            result["recommended_next_action"] = "fix failing full checks before packaging a review bundle"
        elif result["status"] == "pass":
            result["recommended_next_action"] = "normal mode looks healthy; use ./scripts/package-code-review-bundle.sh for changed-files review"

    return result


def print_text(result):
    print("=== Proof Health Summary ===")
    print(f"status={result['status']}")
    print(f"fast_checks_passed={str(result['fast_checks_passed']).lower()}")
    full_value = result['full_checks_passed']
    if full_value is None:
        print("full_checks_passed=not_run")
    else:
        print(f"full_checks_passed={str(full_value).lower()}")
    print(f"release_mode_blocked_by_default={str(result['release_mode_blocked_by_default']).lower()}")
    print(f"live_providers_called={str(result['live_providers_called']).lower()}")
    print(f"published_release_verifier_status={result['published_release_verifier_status']}")
    print(f"recommended_next_action={result['recommended_next_action']}")


def run_self_test():
    script_path = os.environ["CORTEX_PROOF_HEALTH_SUMMARY_SCRIPT"]
    pass_count = 0
    fail_count = 0

    def record(condition, message):
        nonlocal pass_count, fail_count
        if condition:
            print(f"  PASS: {message}")
            pass_count += 1
        else:
            print(f"  FAIL: {message}")
            fail_count += 1

    before_status = run_command(["git", "status", "--short"]).stdout
    before_tags = run_command(["git", "tag", "--list"]).stdout

    print("=== Proof Health Summary Self-Test ===")

    fixture_env = os.environ.copy()
    fixture_env["CORTEX_PROOF_HEALTH_SUMMARY_SELF_TEST_MODE"] = "true"

    completed = subprocess.run([script_path, "--json"], cwd=ROOT, capture_output=True, text=True, env=fixture_env)
    record(completed.returncode == 0, "fixture mode exits successfully")
    payload = {}
    if completed.returncode == 0:
        try:
            payload = json.loads(completed.stdout)
        except json.JSONDecodeError:
            payload = {}
    record(payload.get("status") == "pass", "fixture mode reports pass status")
    record(payload.get("release_mode_blocked_by_default") is True, "fixture mode reports release mode blocked by default")
    record(payload.get("live_providers_called") is False, "fixture mode reports no live provider calls")

    completed = subprocess.run([script_path, "--full", "--json"], cwd=ROOT, capture_output=True, text=True, env=fixture_env)
    full_payload = {}
    if completed.returncode == 0:
        try:
            full_payload = json.loads(completed.stdout)
        except json.JSONDecodeError:
            full_payload = {}
    record(full_payload.get("full_checks_passed") is True, "fixture full mode reports full checks passed")

    invalid = subprocess.run([script_path, "--definitely-invalid-option"], cwd=ROOT, capture_output=True, text=True)
    record(invalid.returncode == 2, "invalid option exits with code 2")

    after_status = run_command(["git", "status", "--short"]).stdout
    after_tags = run_command(["git", "tag", "--list"]).stdout
    record(before_status == after_status, "self-test generated no files")
    record(before_tags == after_tags, "self-test touched no tags")

    print("")
    print(f"=== Self-Test: {pass_count} passed, {fail_count} failed ===")
    if fail_count == 0:
        print("proof_health_summary: SELF-TEST PASS")
        return 0
    print("proof_health_summary: SELF-TEST FAIL")
    return 1


def main():
    try:
        json_output, full_mode, self_test = parse_args(sys.argv[1:])
    except ArgError as exc:
        if "--json" in sys.argv[1:]:
            print(json.dumps({"status": "error", "reason": str(exc)}, indent=2))
        else:
            print(f"ERROR: {exc}")
        return 2

    if self_test:
        return run_self_test()

    result = build_result(full_mode)
    if json_output:
        print(json.dumps(result, indent=2))
    else:
        print_text(result)
    return 0 if result["status"] == "pass" else 1


raise SystemExit(main())
PY