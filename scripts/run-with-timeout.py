#!/usr/bin/env python3
from __future__ import annotations

import argparse
import collections
import os
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Deque, Iterable, TextIO


def eprint(*args: object) -> None:
    print(*args, file=sys.stderr)


def format_seconds(value: float) -> str:
    return f"{value:.1f}s"


def normalize_command(command: list[str]) -> list[str]:
    if command and command[0] == "--":
        command = command[1:]
    if not command:
        raise SystemExit("run-with-timeout.py requires a command after '--'")
    return command


def terminate_process_tree(process: subprocess.Popen[str]) -> None:
    if process.poll() is not None:
        return

    try:
        if os.name == "nt":
            process.terminate()
        else:
            os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        return

    deadline = time.monotonic() + 2.0
    while time.monotonic() < deadline:
        if process.poll() is not None:
            return
        time.sleep(0.1)

    try:
        if os.name == "nt":
            process.kill()
        else:
            os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        return


def print_tail(label: str | None, tail_lines: Iterable[str]) -> None:
    prefix = f"[{label}] " if label else ""
    eprint(f"{prefix}last output lines:")
    had_output = False
    for line in tail_lines:
        had_output = True
        eprint(line)
    if not had_output:
        eprint(f"{prefix}<no captured output>")


def stream_process_output(
    process: subprocess.Popen[str],
    log_handle: TextIO | None,
    recent_lines: Deque[str],
) -> None:
    assert process.stdout is not None
    for raw_line in iter(process.stdout.readline, ""):
        line = raw_line.rstrip("\n")
        print(raw_line, end="")
        if log_handle is not None:
            log_handle.write(raw_line)
            log_handle.flush()
        recent_lines.append(line)
    process.stdout.close()


def run_command(
    command: list[str],
    timeout_seconds: int,
    log_path: str | None,
    tail_lines: int,
    cwd: str | None,
    label: str | None,
) -> int:
    log_handle: TextIO | None = None
    log_file_path: Path | None = None
    if log_path is not None:
        log_file_path = Path(log_path)
        log_file_path.parent.mkdir(parents=True, exist_ok=True)
        log_handle = log_file_path.open("w", encoding="utf-8")

    prefix = f"[{label}] " if label else ""
    command_text = " ".join(command)
    start = time.monotonic()
    recent_lines: Deque[str] = collections.deque(maxlen=max(1, tail_lines))

    try:
        print(f"{prefix}starting ({timeout_seconds}s timeout): {command_text}")
        if cwd:
            print(f"{prefix}cwd: {cwd}")
        if log_file_path is not None:
            print(f"{prefix}log: {log_file_path}")

        popen_kwargs = {
            "cwd": cwd,
            "stdout": subprocess.PIPE,
            "stderr": subprocess.STDOUT,
            "text": True,
            "bufsize": 1,
        }
        if os.name == "nt":
            process = subprocess.Popen(command, creationflags=subprocess.CREATE_NEW_PROCESS_GROUP, **popen_kwargs)  # type: ignore[attr-defined]
        else:
            process = subprocess.Popen(command, start_new_session=True, **popen_kwargs)

        reader = threading.Thread(
            target=stream_process_output,
            args=(process, log_handle, recent_lines),
            daemon=True,
        )
        reader.start()

        timed_out = False
        while True:
            return_code = process.poll()
            if return_code is not None:
                break
            if time.monotonic() - start >= timeout_seconds:
                timed_out = True
                terminate_process_tree(process)
                return_code = process.wait()
                break
            time.sleep(0.1)

        reader.join(timeout=5.0)
        elapsed = time.monotonic() - start

        if timed_out:
            eprint(f"{prefix}timed out after {format_seconds(elapsed)}")
            print_tail(label, recent_lines)
            return 124

        if return_code != 0:
            eprint(f"{prefix}failed with exit code {return_code} after {format_seconds(elapsed)}")
            return int(return_code)

        print(f"{prefix}completed in {format_seconds(elapsed)}")
        return 0
    except KeyboardInterrupt:
        eprint(f"{prefix}interrupted")
        raise
    finally:
        if log_handle is not None:
            log_handle.close()


def self_test() -> int:
    script_path = Path(__file__).resolve()
    start = time.monotonic()

    def check_case(name: str, args: list[str], expected_code: int, log_name: str) -> None:
        with tempfile.TemporaryDirectory(prefix=f"cortex-run-timeout-{name}-") as temp_dir:
            log_path = Path(temp_dir) / log_name
            command = [
                sys.executable,
                str(script_path),
                "--timeout",
                "2",
                "--log",
                str(log_path),
                "--label",
                name,
                "--",
                *args,
            ]
            result = subprocess.run(command, capture_output=True, text=True)
            if result.returncode != expected_code:
                raise SystemExit(
                    f"self-test case '{name}' returned {result.returncode}, expected {expected_code}\n"
                    f"stdout:\n{result.stdout}\nstderr:\n{result.stderr}"
                )
            if not log_path.exists():
                raise SystemExit(f"self-test case '{name}' did not create a log file")

    check_case(
        "success",
        [sys.executable, "-c", "print('success')"],
        0,
        "success.log",
    )
    check_case(
        "failure",
        [sys.executable, "-c", "import sys; print('failure'); sys.exit(3)"],
        3,
        "failure.log",
    )
    check_case(
        "timeout",
        [sys.executable, "-c", "import time; print('sleep'); time.sleep(3)"],
        124,
        "timeout.log",
    )

    elapsed = time.monotonic() - start
    if elapsed > 10:
        raise SystemExit(f"self-test took too long: {format_seconds(elapsed)}")
    print(f"Self-test passed in {format_seconds(elapsed)}")
    return 0


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Run a command with a timeout and live output streaming.")
    parser.add_argument("--timeout", type=int, default=300, help="Timeout in seconds")
    parser.add_argument("--log", help="Optional path to a log file")
    parser.add_argument("--tail-lines", type=int, default=80, help="Tail lines to show on timeout")
    parser.add_argument("--cwd", help="Optional working directory")
    parser.add_argument("--label", help="Optional step label")
    parser.add_argument("--self-test", action="store_true", help="Run internal self-tests")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    if args.self_test:
        return self_test()

    command = normalize_command(args.command)
    return run_command(
        command=command,
        timeout_seconds=max(1, args.timeout),
        log_path=args.log,
        tail_lines=max(1, args.tail_lines),
        cwd=args.cwd,
        label=args.label,
    )


if __name__ == "__main__":
    raise SystemExit(main())