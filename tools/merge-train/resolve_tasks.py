#!/usr/bin/env python3
"""Resolve merge-conflict hunks in a task list.

usage: resolve_tasks.py [TASKS.md]

Task rows are matched by ID: a done/split status wins over todo, doing or
blocked (else ours is kept); rows only on one side are kept (ours first);
other lines take ours.  Exit 1 if conflict markers remain.
"""
import re, sys
if len(sys.argv) > 1 and sys.argv[1] in ('-h', '--help'):
    print(__doc__.strip()); sys.exit(0)
p = sys.argv[1] if len(sys.argv) > 1 else 'TASKS.md'
lines = open(p).read().split('\n')
out, i = [], 0
rid = lambda l: (re.match(r'^\| (T\d+) \|', l) or [None, None])[1]
fin = lambda l: re.search(r'\| (done|split)[^|]*\|\s*$', l) is not None
while i < len(lines):
    l = lines[i]
    if not l.startswith('<<<<<<< '):
        out.append(l); i += 1; continue
    ours, theirs, side = [], [], 0
    i += 1
    while not lines[i].startswith('>>>>>>> '):
        if lines[i].startswith('=======') and side == 0: side = 1
        elif lines[i].startswith('|||||||'): side = 2
        elif side == 0: ours.append(lines[i])
        elif side == 1: theirs.append(lines[i])
        i += 1
    i += 1
    tmap = {rid(t): t for t in theirs if rid(t)}
    used = set()
    for o in ours:
        k = rid(o)
        if k and k in tmap:
            t = tmap[k]; used.add(k)
            out.append(t if fin(t) and not fin(o) else o)
        else:
            out.append(o)
    for t in theirs:
        k = rid(t)
        if k and k not in used and k not in {rid(o) for o in ours}:
            out.append(t)
s = '\n'.join(out)
open(p, 'w').write(s)
sys.exit(1 if re.search(r'^(<<<<<<<|=======|>>>>>>>)', s, re.M) else 0)
