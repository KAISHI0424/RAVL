#!/usr/bin/env python3
"""Runs a workspace's test programs side by side, each on one thread.

    cargo test --workspace --no-run --message-format=json > tests.json
    tools/run_tests_apart.py tests.json [PROGRAMS]

For the coverage job (T3023). A program built with coverage counts every
branch in counters that its threads share without a lock, so in the solver's
loops the cores wait for each other: b737's solution takes four threads 3.6
times as long as one. Programs of their own share nothing, so PROGRAMS (the
number of cores) of them run at a time, with one test and one solver thread
each. Every program runs, as with `cargo test --no-fail-fast`, in its crate's
folder and with the variables of .cargo/config.toml, as cargo runs it. A
program's output comes when it ends, under a line
with its seconds; the last lines name the programs that failed, and the exit
code is then 1.
"""

import json
import os
import subprocess
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor, as_completed

CONFIG = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../.cargo/config.toml")
ALONE = {"RAYON_NUM_THREADS": "1", "RUST_TEST_THREADS": "1"}


def variables():
    """The programs' environment: this one's wins over the file's, as in cargo."""
    with open(CONFIG, "rb") as file:
        return {**tomllib.load(file)["env"], **os.environ, **ALONE}


def programs(messages):
    """(name, program, crate's folder) of each test in cargo's messages."""
    found = []
    for line in messages.splitlines():
        # A build script's or a macro's own words are not cargo's messages.
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if message.get("reason") != "compiler-artifact" or not message["profile"]["test"]:
            continue
        if message["executable"]:
            folder = os.path.dirname(message["manifest_path"])
            source = os.path.relpath(message["target"]["src_path"], folder)
            name = f"{os.path.basename(folder)}/{source}".replace("\\", "/")
            found.append((name, message["executable"], folder))
    return found


def run(program, folder, env):
    start = time.monotonic()
    done = subprocess.run(
        [program],
        cwd=folder,
        env={**env, "CARGO_MANIFEST_DIR": folder},
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    return done.returncode, done.stdout.decode(errors="replace"), time.monotonic() - start


def main(args):
    if len(args) not in (1, 2) or (args[1:] and not args[1].isdecimal()) or args[1:] == ["0"]:
        sys.exit("usage: run_tests_apart.py MESSAGES.json [PROGRAMS]")
    with open(args[0], encoding="utf-8") as file:
        tests = programs(file.read())
    if not tests:
        sys.exit("no test program: are these the messages of `cargo test --no-run`?")
    env = variables()
    failed = []
    with ThreadPoolExecutor(int(args[1]) if args[1:] else os.cpu_count()) as pool:
        waiting = {pool.submit(run, program, folder, env): name for name, program, folder in tests}
        for done in as_completed(waiting):
            code, output, seconds = done.result()
            print(f"== {waiting[done]}: {seconds:.1f} s\n{output}", end="", flush=True)
            if code:
                failed.append(f"{waiting[done]} (exit code {code})")
    print(f"{len(tests)} test programs, {len(failed)} failed")
    if failed:
        sys.exit("\n".join(sorted(failed)))


if __name__ == "__main__":
    main(sys.argv[1:])
