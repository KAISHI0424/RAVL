#!/usr/bin/env python3
"""Patch a copy of AVL's aoutput.f so OUTSTRPB (the FSB command) prints
every real number in ES23.15E3 instead of G12.5, F10.5 and F12.6 (T714).
Only OUTSTRPB's FORMAT statements change; the computation is AVL's own.

Usage: patch.py <aoutput.f>   (edited in place; fails if a format is not
found exactly once inside OUTSTRPB)
"""
import sys

path = sys.argv[1]
src = open(path, encoding="latin-1").read()
start = src.index("      SUBROUTINE OUTSTRPB(LUN)")
end = src.index("      END ! OUTSTRPB", start)
body = src[start:end]

E = "ES23.15E3"
REPLACE = [
    (
        "  206 FORMAT(/2X, 'Sref =',G12.5,3X,'Cref =',G12.5,3X,'Bref =',G12.5\n"
        "     &       /2X, 'Xref =',G12.5,3X,'Yref =',G12.5,3X,'Zref =',G12.5 )\n",
        f"  206 FORMAT(/2X, 'Sref =',{E},3X,'Cref =',{E},3X,\n"
        f"     &       'Bref =',{E}\n"
        f"     &       /2X, 'Xref =',{E},3X,'Yref =',{E},3X,\n"
        f"     &       'Zref =',{E} )\n",
    ),
    (
        "     &        5X,'Surface area Ssurf =',F12.6,\n"
        "     &        5X,'Ave. chord Cave =',F12.6)\n",
        f"     &        5X,'Surface area Ssurf =',{E},\n"
        f"     &        5X,'Ave. chord Cave =',{E})\n",
    ),
    (
        "  213 FORMAT ( 5X,'CFXsurf  =',G12.5,5X,'CMXsurf  =',G12.5,\n"
        "     &        /5X,'CFYsurf  =',G12.5,5X,'CMYsurf  =',G12.5,\n"
        "     &        /5X,'CFZsurf  =',G12.5,5X,'CMZsurf  =',G12.5)\n",
        f"  213 FORMAT ( 5X,'CFXsurf  =',{E},5X,'CMXsurf  =',{E},\n"
        f"     &        /5X,'CFYsurf  =',{E},5X,'CMYsurf  =',{E},\n"
        f"     &        /5X,'CFZsurf  =',{E},5X,'CMZsurf  =',{E})\n",
    ),
    (
        "  217 FORMAT (2X,I4,3(1X,F10.5),4(1X,F10.5),3X,6(1X,G12.5),2(1X,G12.5))\n",
        f"  217 FORMAT (2X,I4,3(1X,{E}),4(1X,{E}),3X,\n"
        f"     &        6(1X,{E}),2(1X,{E}))\n",
    ),
]
for old, new in REPLACE:
    if body.count(old) != 1:
        sys.exit(f"patch.py: format not found once in OUTSTRPB:\n{old}")
    body = body.replace(old, new)
for line in body.splitlines():
    if not line.startswith(("C", "c", "!")) and len(line) > 72:
        sys.exit(f"patch.py: line past column 72: {line}")
open(path, "w", encoding="latin-1").write(src[:start] + body + src[end:])
