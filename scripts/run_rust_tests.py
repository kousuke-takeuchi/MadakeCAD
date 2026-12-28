#!/usr/bin/env python3
"""Run the Rust tests with several test programs at the same time.

`cargo test` starts its test programs one after the other, and this workspace has dozens of them.
This script lets cargo build them, then runs a few at once, and the doc tests beside them. It runs
the same tests as `cargo test --no-fail-fast` with the same package options.

Usage: scripts/run_rust_tests.py -p madake-core -p madake-cli ...
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

WORKSPACE = Path(__file__).resolve().parents[1] / "src-tauri"
# Programs that run at once, and the threads of each. A few long programs would otherwise decide the total.
PROGRAMS = 4
THREADS = max(2, (os.cpu_count() or 4) // 2)
PASSED = re.compile(r"^test result: .*?(\d+) passed; (\d+) failed; (\d+) ignored", re.M)


def test_programs(messages: str) -> list[tuple[str, str]]:
    """The (executable, package folder) pairs in the JSON messages of `cargo test --no-run`."""
    programs = []
    for line in messages.splitlines():
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message.get("executable") and message["profile"]["test"]:
            programs.append((message["executable"], str(Path(message["manifest_path"]).parent)))
    return programs


def totals(output: str) -> tuple[int, int, int]:
    """Passed, failed and ignored tests, summed over every result line of the output."""
    rows = [tuple(map(int, row)) for row in PASSED.findall(output)]
    return tuple(sum(column) for column in zip(*rows)) if rows else (0, 0, 0)


def run(command: list[str], folder: str) -> tuple[str, int, str, float]:
    started = time.monotonic()
    env = {**os.environ, "RUST_TEST_THREADS": os.environ.get("RUST_TEST_THREADS", str(THREADS)), "CARGO_MANIFEST_DIR": folder}
    done = subprocess.run(command, cwd=folder, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    return Path(command[0]).name, done.returncode, done.stdout, time.monotonic() - started


def main(packages: list[str]) -> int:
    built = subprocess.run(
        ["cargo", "test", "--no-run", "--message-format=json-render-diagnostics", *packages],
        cwd=WORKSPACE, stdout=subprocess.PIPE, text=True,
    )
    if built.returncode != 0:
        return built.returncode
    programs = test_programs(built.stdout)
    if not programs:
        print("no test program was built", file=sys.stderr)
        return 1
    commands = [(["cargo", "test", "--doc", "--no-fail-fast", *packages], str(WORKSPACE))]
    commands += [([program], folder) for program, folder in programs]
    with ThreadPoolExecutor(PROGRAMS) as pool:
        results = list(pool.map(lambda c: run(*c), commands))
    for name, code, output, seconds in results:
        print(f"=== {name} ({seconds:.1f}s){'' if code == 0 else f' FAILED with exit code {code}'}\n{output}")
    failed = [name for name, code, _, _ in results if code != 0]
    counts = [totals(output) for _, _, output, _ in results]
    passed, broken, ignored = (sum(column) for column in zip(*counts))
    print(f"{len(programs)} programs: {passed} passed, {broken} failed, {ignored} ignored")
    if failed:
        print("failed: " + ", ".join(failed))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
