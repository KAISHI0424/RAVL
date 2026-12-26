#!/usr/bin/env python3
"""Write a merge train from the open pull requests and the stack tops.

usage: train.py PRS.tsv TOPS [--order NUMBERS]

PRS.tsv is open_prs.sh's file (number, base, head, ...), grouped into
stacks as stacks.py groups it.  TOPS lists stack tops in merge order,
comma separated (12,20).  Output on stdout, the TRAIN.tsv cascade.sh
reads: one row per pull request of each top's stack, bottom to top,
the stacks in TOPS order: number, base, head (tab separated).  A top
that is no stack's top, or whose stack is based on neither main nor
the head of an earlier top, stops it with exit code 2 and the reason
on stderr.

Where several pull requests are based on one head (stacks.py's
"BRANCHING"), stacks.py follows the first one listed and leaves the
others out.  --order 31,32 takes them all, in this order, each with the
pull requests on top of it: the stack's top is then the last one's top.
An order that leaves out one of a head's pull requests, or names one that
has none beside it, stops it too.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from stacks import stacks  # noqa: E402


def ordered(rows, order):
    """The stacks (as stacks.py gives them) with the pull requests on one
    head taken in `order`, or raise ValueError with the reason."""
    by_base = {}
    for r in rows:
        by_base.setdefault(r[1], []).append(r)
    place = {n: k for k, n in enumerate(order)}
    beside = set()
    heads = {r[2] for r in rows}
    for base, kids in by_base.items():
        numbers = [k[0] for k in kids]
        if len(kids) < 2 or base not in heads or not any(n in place for n in numbers):
            continue
        left = [n for n in numbers if n not in place]
        if left:
            raise ValueError("--order leaves out %s, which is based on %s too" % (",".join(left), base))
        beside.update(numbers)
        kids.sort(key=lambda k: place[k[0]])
    for n in order:
        if n not in beside:
            raise ValueError("--order: %s has no pull request beside it" % n)

    def above(row, seen):
        """`row` and every pull request on top of it, bottom to top."""
        out, kids = [row], by_base.get(row[2], [])
        for k in kids if kids and kids[0][0] in beside else kids[:1]:
            if k[2] not in seen:
                seen.add(k[2])
                out += above(k, seen)
        return out

    found = []
    for r in rows:
        if r[1] not in heads:
            chain = above(r, {r[2]})
            found.append([chain[-1][0], chain[-1][2], r[1], ",".join(c[0] for c in chain)])
    return found


def train(rows, tops, order=()):
    """The train's rows for `tops`, or raise ValueError with the reason."""
    by_number = {r[0]: r for r in rows}
    found = ordered(rows, order) if order else stacks(rows)[0]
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
    order = []
    if len(argv) == 5 and argv[3] == "--order":
        order = [n for n in argv[4].split(",") if n]
    if len(argv) != 3 and not order:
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
        out = train(rows, tops, order)
    except ValueError as e:
        print("train.py: %s" % e, file=sys.stderr)
        return 2
    for r in out:
        print("\t".join(r))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
