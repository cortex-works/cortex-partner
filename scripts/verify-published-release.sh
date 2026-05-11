#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

export CORTEX_VERIFY_PUBLISHED_RELEASE_SCRIPT="$0"

exec python3 - "$@" <<'PY'
import json
import os
import shutil
import subprocess
import sys

ROOT = os.getcwd()
DEFAULT_TAG = "v0.1.0-alpha.3"


class ArgError(Exception):
    pass


def parse_args(argv):
    json_output = False
    self_test = False
    tag = DEFAULT_TAG
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg == "--json":
            json_output = True
        elif arg == "--self-test":
            self_test = True
        elif arg == "--tag":
            index += 1
            if index >= len(argv):
                raise ArgError("missing value for --tag")
            tag = argv[index]
        else:
            raise ArgError(f"unknown option: {arg}")
        index += 1
    return tag, json_output, self_test


def run_command(args):
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True)


def gh_available():
    fake = os.environ.get("CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_GH_EXISTS")
    if fake is not None:
        return fake == "true"
    return shutil.which("gh") is not None


def gh_authenticated():
    fake = os.environ.get("CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_GH_AUTH")
    if fake is not None:
        return fake == "true"
    if not gh_available():
        return False
    return run_command(["gh", "auth", "status"]).returncode == 0


def release_view(tag):
    fake_json = os.environ.get("CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_GH_JSON")
    if fake_json is not None:
        return json.loads(fake_json)
    if not gh_available() or not gh_authenticated():
        return None
    completed = run_command(
        ["gh", "release", "view", tag, "--json", "tagName,isPrerelease,assets,url"]
    )
    if completed.returncode != 0:
        return None
    return json.loads(completed.stdout)


def local_tag_target(tag):
    fake = os.environ.get("CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_LOCAL_TAG_TARGET")
    if fake is not None:
        return fake.strip() or None
    completed = run_command(["git", "rev-list", "-n", "1", tag])
    if completed.returncode != 0:
        return None
    value = completed.stdout.strip()
    return value or None


def remote_tag_target(tag):
    fake = os.environ.get("CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_REMOTE_TAG_TARGET")
    if fake is not None:
        return fake.strip() or None

    completed = run_command(["git", "ls-remote", "--tags", "origin", f"refs/tags/{tag}^{{}}"])
    value = completed.stdout.strip()
    if value:
        return value.split()[0]

    completed = run_command(["git", "ls-remote", "--tags", "origin", f"refs/tags/{tag}"])
    value = completed.stdout.strip()
    if value:
        return value.split()[0]
    return None


def expected_assets_for_tag(tag):
    if tag == "v0.1.0-alpha.3":
        return [
            "cortex-partner-v0.1.0-alpha.3-source.zip",
            "cortex-partner-phase1.70-review-artifacts.zip",
            "cortex-partner-code-review-04362ba.zip",
        ]
    return [f"cortex-partner-{tag}-source.zip"]


def build_result(tag):
    release = release_view(tag)
    expected_assets = expected_assets_for_tag(tag)
    release_exists = release is not None
    prerelease = bool(release.get("isPrerelease")) if release_exists else False
    actual_assets = []
    if release_exists:
        for asset in release.get("assets", []):
            if isinstance(asset, dict) and isinstance(asset.get("name"), str):
                actual_assets.append(asset["name"])
    missing_assets = [asset for asset in expected_assets if asset not in actual_assets]
    local_target = local_tag_target(tag)
    remote_target = remote_tag_target(tag)
    tag_target = local_target or remote_target or ""

    reasons = []
    if not gh_available():
        reasons.append("gh_unavailable")
    elif not gh_authenticated():
        reasons.append("gh_auth_failed")
    if not release_exists:
        reasons.append("release_missing")
    elif not prerelease:
        reasons.append("release_not_prerelease")
    if missing_assets:
        reasons.append("missing_assets")
    if not local_target:
        reasons.append("local_tag_missing")
    if not remote_target:
        reasons.append("remote_tag_missing")

    return {
        "status": "pass" if not reasons else "fail",
        "tag": tag,
        "tag_target": tag_target,
        "release_exists": release_exists,
        "prerelease": prerelease,
        "expected_assets_present": not missing_assets,
        "missing_assets": missing_assets,
        "actions_performed": [],
        "gh_available": gh_available(),
        "gh_authenticated": gh_authenticated(),
        "local_tag_exists": local_target is not None,
        "remote_tag_exists": remote_target is not None,
        "release_url": release.get("url", "") if release_exists else "",
        "expected_assets": expected_assets,
        "asset_names": actual_assets,
        "reason": ",".join(reasons),
    }


def print_text(result):
    print("=== Published Release Verifier ===")
    print(f"status={result['status']}")
    print(f"tag={result['tag']}")
    print(f"tag_target={result['tag_target'] or 'missing'}")
    print(f"release_exists={str(result['release_exists']).lower()}")
    print(f"prerelease={str(result['prerelease']).lower()}")
    print(f"expected_assets_present={str(result['expected_assets_present']).lower()}")
    print(f"missing_assets={','.join(result['missing_assets']) if result['missing_assets'] else 'none'}")
    print(f"gh_available={str(result['gh_available']).lower()}")
    print(f"gh_authenticated={str(result['gh_authenticated']).lower()}")
    print(f"local_tag_exists={str(result['local_tag_exists']).lower()}")
    print(f"remote_tag_exists={str(result['remote_tag_exists']).lower()}")
    print("actions_performed=[]")
    if result["release_url"]:
        print(f"release_url={result['release_url']}")


def print_json(result):
    print(json.dumps(result, indent=2))


def run_self_test():
    script_path = os.environ["CORTEX_VERIFY_PUBLISHED_RELEASE_SCRIPT"]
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

    print("=== Published Release Verifier Self-Test ===")

    fixture_payload = {
        "tagName": "v0.1.0-alpha.3",
        "isPrerelease": True,
        "assets": [
            {"name": "cortex-partner-v0.1.0-alpha.3-source.zip"},
            {"name": "cortex-partner-phase1.70-review-artifacts.zip"},
            {"name": "cortex-partner-code-review-04362ba.zip"},
        ],
        "url": "https://example.invalid/releases/v0.1.0-alpha.3",
    }
    fixture_env = os.environ.copy()
    fixture_env.update(
        {
            "CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_GH_EXISTS": "true",
            "CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_GH_AUTH": "true",
            "CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_GH_JSON": json.dumps(fixture_payload),
            "CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_LOCAL_TAG_TARGET": "04362ba553f18f1e6b0c092476ba85b55c554a4c",
            "CORTEX_VERIFY_PUBLISHED_RELEASE_FAKE_REMOTE_TAG_TARGET": "04362ba553f18f1e6b0c092476ba85b55c554a4c",
        }
    )
    completed = subprocess.run([script_path, "--json"], cwd=ROOT, capture_output=True, text=True, env=fixture_env)
    record(completed.returncode == 0, "fixture mode exits successfully")
    payload = {}
    if completed.returncode == 0:
        try:
            payload = json.loads(completed.stdout)
        except json.JSONDecodeError:
            payload = {}
    record(payload.get("status") == "pass", "fixture mode reports pass status")
    record(payload.get("expected_assets_present") is True, "fixture mode reports expected assets present")
    record(payload.get("actions_performed") == [], "fixture mode reports no actions performed")

    invalid = subprocess.run([script_path, "--definitely-invalid-option"], cwd=ROOT, capture_output=True, text=True)
    record(invalid.returncode == 2, "invalid option exits with code 2")

    after_status = run_command(["git", "status", "--short"]).stdout
    after_tags = run_command(["git", "tag", "--list"]).stdout
    record(before_status == after_status, "self-test generated no files")
    record(before_tags == after_tags, "self-test touched no tags")

    print("")
    print(f"=== Self-Test: {pass_count} passed, {fail_count} failed ===")
    if fail_count == 0:
        print("verify_published_release: SELF-TEST PASS")
        return 0
    print("verify_published_release: SELF-TEST FAIL")
    return 1


def main():
    try:
        tag, json_output, self_test = parse_args(sys.argv[1:])
    except ArgError as exc:
        if "--json" in sys.argv[1:]:
            print(
                json.dumps(
                    {
                        "status": "error",
                        "reason": str(exc),
                        "tag": DEFAULT_TAG,
                        "tag_target": "",
                        "release_exists": False,
                        "prerelease": False,
                        "expected_assets_present": False,
                        "missing_assets": [],
                        "actions_performed": [],
                    },
                    indent=2,
                )
            )
        else:
            print(f"ERROR: {exc}")
        return 2

    if self_test:
        return run_self_test()

    result = build_result(tag)
    if json_output:
        print_json(result)
    else:
        print_text(result)
    return 0 if result["status"] == "pass" else 1


raise SystemExit(main())
PY