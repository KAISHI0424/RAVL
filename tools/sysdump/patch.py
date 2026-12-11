#!/usr/bin/env python3
"""Patch a copy of AVL's amode.f so the MODE menu's S and SC commands print
the system matrices they computed (T374): before SYSSHO prints them with
4 digits, one header line and every row of ASYS, BSYS and RSYS with 17
significant digits (ES25.16E3), as SYSMAT (S) or APPMAT (SC) left them,
without SYSSHO's sign changes. Only print statements are added; the
computation is AVL's own.

Usage: patch.py <amode.f>   (edited in place; fails if the anchor is not
found exactly once)
"""
import sys

path = sys.argv[1]
src = open(path, encoding="latin-1").read()
anchor = (
    "          LU = 6\n"
    "          CALL SYSSHO(LU,ASYS,BSYS,RSYS,NSYS)\n"
)
if src.count(anchor) != 1:
    sys.exit("patch.py: anchor not found once in amode.f")
probe = (
    "C------- T374 probe: the system matrices at full precision\n"
    "          WRITE(*,9301) COMAND(1:2), IR, NSYS, NCONTROL\n"
    "          DO K = 1, NSYS\n"
    "            WRITE(*,9302) K, (ASYS(K,L),L=1,NSYS)\n"
    "            WRITE(*,9303) K, (BSYS(K,L),L=1,NCONTROL)\n"
    "            WRITE(*,9304) K, RSYS(K)\n"
    "          ENDDO\n"
    " 9301     FORMAT(' SYSCASE ',A2,3I4)\n"
    " 9302     FORMAT(' SYSA',I4,12ES25.16E3)\n"
    " 9303     FORMAT(' SYSB',I4,20ES25.16E3)\n"
    " 9304     FORMAT(' SYSR',I4,ES25.16E3)\n"
)
for line in probe.splitlines():
    if not line.startswith(("C", "c")) and len(line) > 72:
        sys.exit(f"patch.py: line past column 72: {line}")
start = src.index("      SUBROUTINE MODE")
end = src.index("      SUBROUTINE EIGLST", start)
for label in ("9301", "9302", "9303", "9304"):
    if f" {label} " in src[start:end]:
        sys.exit(f"patch.py: label {label} already used in MODE")
open(path, "w", encoding="latin-1").write(src.replace(anchor, probe + anchor))
