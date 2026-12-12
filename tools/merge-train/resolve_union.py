#!/usr/bin/env python3
"""Resolve merge-conflict hunks that only add declarations.

usage: resolve_union.py FILE...

A hunk is resolved when every line on both sides is a module, use or cfg
line, or a Cargo members or dependency line: ours is kept, then theirs'
lines that ours lacks.  Other hunks stay.  Exit 1 if any hunk is left.
"""
import re, sys
if len(sys.argv) < 2 or sys.argv[1] in ('-h', '--help'):
    print(__doc__.strip()); sys.exit(0 if len(sys.argv) > 1 else 2)
ok = re.compile(r'^\s*(# |#\[cfg\(.*\)\]|pub mod |mod |pub use |"crates/|[a-z0-9_-]+ = )')
bad = 0
for p in sys.argv[1:]:
    lines = open(p).read().split('\n'); out = []; i = 0
    while i < len(lines):
        if not lines[i].startswith('<<<<<<< '):
            out.append(lines[i]); i += 1; continue
        start = i; ours, theirs, side = [], [], 0; i += 1
        while not lines[i].startswith('>>>>>>> '):
            if lines[i].startswith('=======') and side == 0: side = 1
            elif side == 0: ours.append(lines[i])
            else: theirs.append(lines[i])
            i += 1
        i += 1
        if all(ok.match(l) or not l.strip() for l in ours + theirs):
            out += ours + [t for t in theirs if t not in ours]
        else:
            out += lines[start:i]; bad = 1
    open(p, 'w').write('\n'.join(out))
sys.exit(bad)
