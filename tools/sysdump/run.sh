#!/usr/bin/env bash
# System-matrix dump (T374): builds a copy of the pinned AVL whose MODE
# menu prints the matrices of its S (SYSMAT) and SC (APPMAT, with the
# apparent mass) commands at full precision (tools/sysdump/patch.py adds
# only print statements), runs, for each run case i of <case>.run, the
# session "MODE, i, S, SC" after AVL's start-up (which reads <case>.mass and
# <case>.run), and writes reference/outputs/<case>/sys.txt:
#   # comment lines
#   SYS <run case> <NSYS> <NCONTROL>
#   ASYS <i> <ASYS(i,1..NSYS)>        (SYSMAT, every row)
#   BSYS <i> <BSYS(i,1..NCONTROL)>
#   RSYS <i> <RSYS(i)>
#   AAPP <i> ..., BAPP <i> ..., RAPP <i> ...   (the same from APPMAT)
# Values are AVL's own (without SYSSHO's sign changes), ES25.16E3.
#
# Usage: tools/sysdump/run.sh [--ver 3.52] <case>...   (default: plane b737 supra)
# Needs gfortran, make and the X11 headers (tools/build_avl.sh installs
# them). Exit code 1 if the build or a run fails.
set -euo pipefail

VER=3.52
CASES=()
while [ $# -gt 0 ]; do
    case "$1" in
        --ver) VER="$2"; shift 2 ;;
        *) CASES+=("$1"); shift ;;
    esac
done
[ ${#CASES[@]} -gt 0 ] || CASES=(plane b737 supra)

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC="$ROOT/reference/avl-$VER"
WORK="$ROOT/reference/build/avl-sys-$VER"
AVL="$WORK/bin/avl"
PATCH="$ROOT/tools/sysdump/patch.py"

if [ ! -x "$AVL" ] || [ "$PATCH" -nt "$AVL" ] || [ "$0" -nt "$AVL" ]; then
    rm -rf "$WORK"
    mkdir -p "$(dirname "$WORK")"
    cp -r "$SRC" "$WORK"
    python3 "$PATCH" "$WORK/src/amode.f"
    LOG="$WORK.log"
    : > "$LOG"
    make -C "$WORK/plotlib" gfortranDP >>"$LOG" 2>&1
    make -C "$WORK/eispack" -f Makefile.gfortran >>"$LOG" 2>&1
    make -C "$WORK/bin" -f Makefile.gfortranDP avl PLTLIB="-lX11" >>"$LOG" 2>&1 \
        || { echo "error: sysdump build failed, see $LOG" >&2; tail -20 "$LOG" >&2; exit 1; }
fi

STATUS=0
for CASE in "${CASES[@]}"; do
    RUN="$(mktemp -d)"
    cp -r "$SRC/runs/." "$RUN/"
    NRUN=$(grep -c '^ Run case' "$RUN/$CASE.run")
    {
        printf 'mode\n'
        for I in $(seq 1 "$NRUN"); do
            printf '%s\ns\n\nsc\n\n' "$I"
        done
        printf '\nquit\n'
    } > "$RUN/keys.txt"
    set +e
    (cd "$RUN" && GFORTRAN_UNBUFFERED_ALL=y timeout 300 "$AVL" "$CASE.avl" < keys.txt > avl.log 2>&1)
    RC=$?
    set -e
    N=$(grep -c '^ SYSCASE' "$RUN/avl.log" || true)
    if [ "$RC" -eq 0 ] && [ "$N" -eq $((2 * NRUN)) ]; then
        OUT="$ROOT/reference/outputs/$CASE/sys.txt"
        {
            echo "# AVL $VER system matrices of $CASE (tools/sysdump/run.sh, T374): MODE, S and SC per run case"
            awk '
                /^ SYSCASE/ { app = ($2 == "SC"); if (!app) print "SYS", $3, $4, $5; next }
                /^ SYS[ABR]/ {
                    key = substr($1, 4, 1)
                    $1 = (app ? key "APP" : key "SYS")
                    print
                }' "$RUN/avl.log"
        } > "$OUT"
        echo "$CASE: $OUT ($NRUN run cases)"
    else
        echo "$CASE: sysdump failed (exit $RC, $N of $((2 * NRUN)) matrices)" >&2
        tail -5 "$RUN/avl.log" >&2
        STATUS=1
    fi
    rm -rf "$RUN"
done
exit "$STATUS"
