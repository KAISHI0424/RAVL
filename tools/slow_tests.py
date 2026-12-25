#!/usr/bin/env python3
"""Finds the test files that one CI machine runs far slower than another.

    tools/slow_tests.py jobs RUN              # the test jobs of a `ci.yml` run
    tools/slow_tests.py log JOB mac.log       # saves a job's log, with `gh api`
    tools/slow_tests.py compare mac.log linux.log [ROWS]

`compare` reads two logs of `cargo test --workspace` and prints, for the ROWS
(20) files that cost the first machine the most extra time, the seconds on
each and how many times longer the first took. A file's time is from its
"Running" line to the next one's, so it holds the start of the program and,
for the last file of a crate, nothing of the build: cargo builds all first.
docs/ci-mac-jobs.md tells what this found.
"""

import re
import subprocess
import sys
from datetime import datetime

REPO = "repos/KAISHI0424/VOLAR"
COLOUR = re.compile(r"\x1b\[[0-9;]*m")
LINE = re.compile(r"\ufeff?(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{6})\d*Z ?(.*)")
# The folder after `build` is the crate's name; a doc test names its own.
RUNNING = re.compile(r"\s+Running (?:unittests )?(\S+) \(.*[/\\]build[/\\]([\w-]+)[/\\]")
DOC = re.compile(r"\s+Doc-tests (\S+)$")


def times(text):
    """Seconds by (crate, file) of a job's log; a doc test's file is `doc tests`."""
    found, at, since, now = {}, None, None, None
    for line in text.splitlines():
        stamped = LINE.match(line)
        if not stamped:
            continue
        now = datetime.fromisoformat(stamped[1])
        words = COLOUR.sub("", stamped[2])
        running, doc = RUNNING.match(words), DOC.match(words)
        # The steps after the tests start with a group or a command.
        over = words.startswith(("##[", "[command]", "Post job cleanup"))
        if running or doc or (over and at):
            if at:
                found[at] = found.get(at, 0.0) + (now - since).total_seconds()
            at = None
            if running:
                at = (running[2], running[1].replace("\\", "/"))
            elif doc:
                at = (doc[1].replace("_", "-"), "doc tests")
            since = now
    if at:
        found[at] = found.get(at, 0.0) + (now - since).total_seconds()
    return found


def compare(first, second, rows=20):
    """The table of the files that cost the first machine the most extra time."""
    a, b = times(first), times(second)
    if not a or not b:
        sys.exit("no test file in the log: is it a job that ran `cargo test`?")
    both = a.keys() & b.keys()
    whole = [sum(t[k] for k in both) for t in (a, b)]
    out = [
        f"{len(both)} test files in both logs: {whole[0] / 60:.1f} and {whole[1] / 60:.1f} minutes",
    ]
    left = len(a.keys() ^ b.keys())
    if left:
        out.append(f"{left} in one log only, left out")
    out += ["", "| Crate | Test file | First (s) | Second (s) | Times |", "|-------|-----------|-----------|------------|-------|"]
    for key in sorted(both, key=lambda k: (b[k] - a[k], k))[:rows]:
        ratio = f"{a[key] / b[key]:.1f}" if b[key] > 0 else "-"
        out.append(f"| {key[0]} | `{key[1]}` | {a[key]:.1f} | {b[key]:.1f} | {ratio} |")
    return "\n".join(out)


def api(*args):
    """What GitHub answers to a GET, as text."""
    out = subprocess.run(["gh", "api", *args], capture_output=True, text=True, check=False)
    if out.returncode != 0:
        sys.exit(f"{args[0]}: {out.stderr.strip()}")
    return out.stdout


def read(path):
    with open(path, encoding="utf-8", errors="replace") as file:
        return file.read()


def main(args):
    match args:
        case ["jobs", run]:
            wanted = '.jobs[] | select(.name | contains("test")) | "\\(.id) \\(.name) \\(.conclusion)"'
            print(api(f"{REPO}/actions/runs/{run}/jobs?per_page=100", "--jq", wanted), end="")
        case ["log", job, path]:
            text = api(f"{REPO}/actions/jobs/{job}/logs")
            with open(path, "w", encoding="utf-8") as file:
                file.write(text)
        case ["compare", first, second]:
            print(compare(read(first), read(second)))
        case ["compare", first, second, rows] if rows.isdigit() and int(rows) > 0:
            print(compare(read(first), read(second), int(rows)))
        case _:
            sys.exit(__doc__.strip())


if __name__ == "__main__":
    main(sys.argv[1:])
