#!/usr/bin/env python3
"""Write a merge train from the open pull requests and the stack tops.

usage: train.py PRS.tsv TOPS

PRS.tsv is open_prs.sh's file (number, base, head, ...), grouped into
stacks as stacks.py groups it.  TOPS lists stack tops in merge order,
comma separated (12,20).  Output on stdout, the TRAIN.tsv cascade.sh
reads: one row per pull request of each top's stack, bottom to top,
the stacks in TOPS order: number, base, head (tab separated).  A top
that is no stack's top, or whose stack is based on neither main nor
the head of an earlier top, stops it with exit code 2 and the reason
on stderr.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from stacks import stacks  # noqa: E402


def train(rows, tops):
    """The train's rows for `tops`, or raise ValueError with the reason."""
    by_number = {r[0]: r for r in rows}
    found, _ = stacks(rows)
    by_top = {s[0]: s for s in found}
    out, heads = [], set()
    for top in tops:
        s = by_top.get(top)
        if s is None:
            raise ValueError("%s is not the top of a stack" % top)
        base = s[2]
        if base != "main" and base not in heads:
            raise ValueError(
                "top %s: its stack is based on %s, not main or an earlier top" % (top, base))
        for n in s[3].split(","):
            r = by_number[n]
            out.append((r[0], r[1], r[2]))
        heads.add(s[1])
    return out


def main(argv):
    if len(argv) == 2 and argv[1] in ("-h", "--help"):
        print(__doc__.strip())
        return 0
    if len(argv) != 3:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    rows = []
    for line in open(argv[1], encoding="utf-8"):
        line = line.rstrip("\n")
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        if len(cols) < 3:
            print("train.py: need number, base, head: %r" % line, file=sys.stderr)
            return 2
        rows.append(cols)
    tops = [t for t in argv[2].split(",") if t]
    try:
        out = train(rows, tops)
    except ValueError as e:
        print("train.py: %s" % e, file=sys.stderr)
        return 2
    for r in out:
        print("\t".join(r))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
