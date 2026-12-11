#!/usr/bin/env python3
"""Patch a copy of AVL's amode.f so the MODE menu's S and SC commands print
the system matrices they computed (T374), with the state and totals
SYSMAT read (T839): before SYSSHO prints them with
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
    "C------- T839: the state and totals SYSMAT read\n"
    "          WRITE(*,9305) ALFA, BETA, (VINF(K),K=1,3),\n"
    "     &                  (WROT(K),K=1,3)\n"
    "          WRITE(*,9306) UNITL, SREF, CREF, BREF, (XYZREF(K),K=1,3)\n"
    "          WRITE(*,9307) (DELCON(K),K=1,NCONTROL)\n"
    "          WRITE(*,9308) (PARVAL(K,IR),K=1,IPTOT)\n"
    "          DO K = 1, 3\n"
    "            WRITE(*,9309) K, (AMASS(K,L),L=1,3)\n"
    "          ENDDO\n"
    "          DO K = 1, 3\n"
    "            WRITE(*,9310) K, (AINER(K,L),L=1,3)\n"
    "          ENDDO\n"
    "          WRITE(*,9311) (CFTOT(K),K=1,3), (CMTOT(K),K=1,3)\n"
    "          DO L = 1, 6\n"
    "            WRITE(*,9312) L, (CFTOT_U(K,L),K=1,3),\n"
    "     &                       (CMTOT_U(K,L),K=1,3)\n"
    "          ENDDO\n"
    "          DO L = 1, NCONTROL\n"
    "            WRITE(*,9313) L, (CFTOT_D(K,L),K=1,3),\n"
    "     &                       (CMTOT_D(K,L),K=1,3)\n"
    "          ENDDO\n"
    "          DO K = 1, NSYS\n"
    "            WRITE(*,9302) K, (ASYS(K,L),L=1,NSYS)\n"
    "            WRITE(*,9303) K, (BSYS(K,L),L=1,NCONTROL)\n"
    "            WRITE(*,9304) K, RSYS(K)\n"
    "          ENDDO\n"
    " 9301     FORMAT(' SYSCASE ',A2,3I4)\n"
    " 9302     FORMAT(' SYSA',I4,12ES25.16E3)\n"
    " 9303     FORMAT(' SYSB',I4,20ES25.16E3)\n"
    " 9304     FORMAT(' SYSR',I4,ES25.16E3)\n"
    " 9305     FORMAT(' SYSSTATE',8ES25.16E3)\n"
    " 9306     FORMAT(' SYSREF',7ES25.16E3)\n"
    " 9307     FORMAT(' SYSDELCON',40ES25.16E3)\n"
    " 9308     FORMAT(' SYSPARVAL',100ES25.16E3)\n"
    " 9309     FORMAT(' SYSAMASS',I2,3ES25.16E3)\n"
    " 9310     FORMAT(' SYSAINER',I2,3ES25.16E3)\n"
    " 9311     FORMAT(' SYSFTOT',6ES25.16E3)\n"
    " 9312     FORMAT(' SYSFTOTU',I2,6ES25.16E3)\n"
    " 9313     FORMAT(' SYSFTOTD',I3,6ES25.16E3)\n"
)
for line in probe.splitlines():
    if not line.startswith(("C", "c")) and len(line) > 72:
        sys.exit(f"patch.py: line past column 72: {line}")
start = src.index("      SUBROUTINE MODE")
end = src.index("      SUBROUTINE EIGLST", start)
for label in [str(n) for n in range(9301, 9314)]:
    if f" {label} " in src[start:end]:
        sys.exit(f"patch.py: label {label} already used in MODE")
open(path, "w", encoding="latin-1").write(src.replace(anchor, probe + anchor))
