#!/usr/bin/env python3
"""Patch a copy of AVL's aoper.f so EXEC prints its Newton system (T334):
at every iteration, before LUDCMP, the state the system was built at
(ALFA, BETA, WROT, DELCON) and each row's residual VRES and Jacobian row
VSYS, all in ES24.15E3. Only print statements are added; the computation
is AVL's own.

Usage: patch.py <aoper.f>   (edited in place; fails if the anchor is not
found exactly once)
"""
import sys

path = sys.argv[1]
src = open(path, encoding="latin-1").read()
anchor = "C------ LU-factor,  and back-substitute RHS\n"
if src.count(anchor) != 1:
    sys.exit("patch.py: anchor not found once in aoper.f")
probe = (
    "C------ T334 probe: the Newton system as built\n"
    "        WRITE(*,9101) ITER, ALFA, BETA, (WROT(K),K=1,3)\n"
    "        WRITE(*,9102) (DELCON(K),K=1,NCONTROL)\n"
    "        DO K = 1, NVTOT\n"
    "          WRITE(*,9103) K, VRES(K), (VSYS(K,L),L=1,NVTOT)\n"
    "        ENDDO\n"
    " 9101   FORMAT(' XSTATE',I4,5ES24.15E3)\n"
    " 9102   FORMAT(' XDELCON',40ES24.15E3)\n"
    " 9103   FORMAT(' XROW',I4,41ES24.15E3)\n"
)
for line in probe.splitlines():
    if not line.startswith(("C", "c")) and len(line) > 72:
        sys.exit(f"patch.py: line past column 72: {line}")
for label in ("9101", "9102", "9103"):
    start = src.index("      SUBROUTINE EXEC")
    end = src.index("      END ! EXEC", start)
    if f" {label} " in src[start:end]:
        sys.exit(f"patch.py: label {label} already used in EXEC")
open(path, "w", encoding="latin-1").write(src.replace(anchor, probe + anchor))
