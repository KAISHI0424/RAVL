#!/usr/bin/env python3
"""Rewrites every snapshot the Rust tests compare with, and says what changed.

    tools/update_snapshots.py [--check]

A test that keeps its expected output in a file writes the file again when
VOLAR_UPDATE_SNAPSHOTS is 1. This finds those tests by that name in their
source, so a new one needs no entry here, and runs them all (T3055): a new key
in a command's JSON can't leave a snapshot behind. Each changed file is named,
a JSON file with the keys that came, went or changed. With --check the files
are put back and the exit code is 1 when one changed; the working tree must
then have no change of its own, since git puts them back.

Linux with glibc only: the snapshots hold numbers of its math library.
"""

import json
import os
import platform
import re
import subprocess
import sys
import tempfile

ROOT = os.environ.get("VOLAR_SNAPSHOTS_ROOT") or os.path.join(
    os.path.dirname(os.path.abspath(__file__)), ".."
)
APART = os.path.join(os.path.dirname(os.path.abspath(__file__)), "run_tests_apart.py")
READS = re.compile(r'env::var(_os)?\(\s*"VOLAR_UPDATE_SNAPSHOTS"\s*\)')


def git(*args):
    """git's output as bytes, from the root."""
    return subprocess.run(["git", *args], cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout


def names(*args):
    """The paths a git command lists with -z."""
    return [name.decode() for name in git(*args).split(b"\0") if name]


def targets():
    """cargo's arguments for the tests that read the variable."""
    packages, tests = set(), set()
    for path in names("ls-files", "-z", "-co", "--exclude-standard", "crates"):
        if not path.endswith(".rs"):
            continue
        with open(os.path.join(ROOT, path), encoding="utf-8") as file:
            if not READS.search(file.read()):
                continue
        _, crate, folder, *rest = path.split("/")
        if folder == "src":
            tests.add("--lib")
        elif folder == "tests" and len(rest) == 1:
            tests.add(f"--test={rest[0].removesuffix('.rs')}")
        else:
            sys.exit(f"{path} writes snapshots, but is neither in src/ nor a test of its own")
        packages.add(f"--package={crate}")
    if not packages:
        sys.exit("no test reads VOLAR_UPDATE_SNAPSHOTS")
    return sorted(packages) + sorted(tests)


def leaves(value, path=""):
    """The path and value of every number, text and empty list of a JSON value."""
    if isinstance(value, dict) and value:
        for key, inner in value.items():
            yield from leaves(inner, f"{path}.{key}")
    elif isinstance(value, list) and value:
        for k, inner in enumerate(value):
            yield from leaves(inner, f"{path}[{k}]")
    else:
        yield path, json.dumps(value)


def json_changes(old, new):
    """What differs between two JSON texts, a line per key, items of a list
    counted together; none for a text that is not JSON."""
    try:
        old, new = dict(leaves(json.loads(old))), dict(leaves(json.loads(new)))
    except ValueError:
        return []
    found = {}
    for path in [*new, *(p for p in old if p not in new)]:
        word = "new" if path not in old else "gone" if path not in new else "changed"
        if word != "changed" or old[path] != new[path]:
            key = word, re.sub(r"\[\d+\]", "[]", path).lstrip(".")
            found[key] = found.get(key, 0) + 1
    return [f"  {word}: {key} ({n} times)" for (word, key), n in found.items()]


def changed_files():
    """The files git finds changed, and those it doesn't know."""
    return set(names("diff", "--name-only", "-z", "HEAD")) | set(
        names("ls-files", "-z", "-o", "--exclude-standard")
    )


def contents(path):
    """The file's bytes, or None without one."""
    try:
        with open(os.path.join(ROOT, path), "rb") as file:
            return file.read()
    except FileNotFoundError:
        return None


def main(args):
    if args not in ([], ["--check"]):
        sys.exit("usage: update_snapshots.py [--check]")
    if platform.libc_ver()[0] != "glibc":
        sys.exit("the snapshots hold the numbers of Linux's glibc: run this there")
    mine = {path: contents(path) for path in changed_files()}
    if args and mine:
        sys.exit(f"--check needs a tree without changes: {', '.join(sorted(mine))}")
    build = ["cargo", "test", "--release", *targets(), "--no-run", "--message-format=json"]
    messages = subprocess.run(build, cwd=ROOT, stdout=subprocess.PIPE)
    if messages.returncode:
        sys.exit("the tests don't build")
    with tempfile.TemporaryDirectory() as folder:
        listed = os.path.join(folder, "tests.json")
        with open(listed, "wb") as file:
            file.write(messages.stdout)
        ran = subprocess.run(
            [sys.executable, APART, listed],
            env={**os.environ, "VOLAR_UPDATE_SNAPSHOTS": "1"},
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
        )
    # Against what was there before: a file changed by hand counts only if
    # its test wrote it again.
    known = set(names("ls-files", "-z"))
    changed = 0
    for path in sorted(changed_files() | set(mine)):
        old = mine[path] if path in mine else git("show", f"HEAD:{path}") if path in known else None
        now = contents(path)
        if now == old:
            continue
        changed += 1
        print(f"{path}{'' if old is not None else ' (new file)'}")
        if old and now:
            print("".join(f"{line}\n" for line in json_changes(old, now)), end="")
        if args and path in known:
            git("checkout", "--", path)
        elif args:
            os.remove(os.path.join(ROOT, path))
    print(f"{changed} snapshots changed")
    if ran.returncode:
        sys.stdout.flush()
        sys.stdout.buffer.write(ran.stdout[-4000:])
        sys.exit("a test failed even so")
    if args and changed:
        sys.exit("run tools/update_snapshots.py and look at its changes")


if __name__ == "__main__":
    main(sys.argv[1:])
