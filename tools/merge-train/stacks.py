#!/usr/bin/env python3
"""Group open pull requests into stacks.

usage: stacks.py PRS.tsv

PRS.tsv rows (tab separated): number, base branch, head branch, then any
other columns (ignored).  A stack starts at a pull request whose base is
not the head of another open pull request and follows the pull requests
based on its head upwards.  Output, one row per stack, tab separated:
top number, top head, root base, numbers bottom..top, heads bottom..top.
A head with two pull requests on it is reported on stderr ("BRANCHING")
and the stack follows the first one listed.
"""
import sys


def stacks(rows):
    heads = {r[2] for r in rows}
    by_base = {}
    for r in rows:
        by_base.setdefault(r[1], []).append(r)
    out, warnings = [], []
    for n, b, h, *_ in rows:
        if b in heads:
            continue
        chain = [(n, h)]
        cur, seen = h, {h}
        while cur in by_base:
            kids = by_base[cur]
            if len(kids) > 1:
                warnings.append("BRANCHING at %s: %s" % (cur, ",".join(k[0] for k in kids)))
            k = kids[0]
            if k[2] in seen:
                warnings.append("CYCLE at %s" % k[2])
                break
            seen.add(k[2])
            chain.append((k[0], k[2]))
            cur = k[2]
        out.append([chain[-1][0], chain[-1][1], b,
                    ",".join(c[0] for c in chain), ",".join(c[1] for c in chain)])
    return out, warnings


def main(argv):
    if len(argv) != 2 or argv[1] in ("-h", "--help"):
        print(__doc__.strip())
        return 0 if len(argv) == 2 else 2
    rows = []
    for line in open(argv[1], encoding="utf-8"):
        line = line.rstrip("\n")
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        if len(cols) < 3:
            print("stacks.py: need number, base, head: %r" % line, file=sys.stderr)
            return 2
        rows.append(cols)
    out, warnings = stacks(rows)
    for w in warnings:
        print(w, file=sys.stderr)
    for r in out:
        print("\t".join(r))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
