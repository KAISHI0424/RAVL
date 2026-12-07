#!/usr/bin/env bash
# EXEC probe (T334): builds a copy of the pinned AVL whose EXEC prints its
# Newton system at every iteration (tools/probes/exec/patch.py adds only
# print statements), runs OPER, run case 1, X for each sample, and saves
# the printed lines (XSTATE, XDELCON, XROW) as
#   tests/data/probes/exec/<case>-1.txt
#
# With --opt r (T754) or --opt a (T755) the session first toggles that
# item of OPER's option menu (O): R, rates in body axes instead of
# stability axes (LSA_RATES off); A, geometric axes instead of the standard
# ones (LNASA_SA off). The lines then go to <case>-1-<opt>.txt.
#
# With --deldes "v1 v2 ..." (T765) the session first gives design variable
# k the change v_k (OPER's DE command) and the lines go to <case>-1-g.txt.
# --set "a c 0.6;..." adds OPER lines (separated by ';') before X, to give
# run case 1 other constraints.
#
# Usage: tools/probes/exec/run.sh <case>... [--ver 3.52] [--opt r|a]
#            [--deldes "v..."] [--set "line;..."]
#   e.g. tools/probes/exec/run.sh vanilla plane bd b737 testdes supra
#        tools/probes/exec/run.sh plane bd --opt r
#        tools/probes/exec/run.sh testdes --deldes "0.5 -0.25 0.75 -1.0 0.125" --set "a c 0.6"
# Needs gfortran, make and the X11 headers (tools/build_avl.sh installs
# them). Exit code 1 if the build or a run fails.
set -euo pipefail

VER=3.52
OPT=""
DELDES=""
SET=""
CASES=()
while [ $# -gt 0 ]; do
    case "$1" in
        --ver) VER="$2"; shift 2 ;;
        --opt) OPT="$2"; shift 2 ;;
        --deldes) DELDES="$2"; shift 2 ;;
        --set) SET="$2"; shift 2 ;;
        *) CASES+=("$1"); shift ;;
    esac
done
[ ${#CASES[@]} -gt 0 ] || { echo "usage: run.sh <case>... [--ver X]" >&2; exit 1; }

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
SRC="$ROOT/reference/avl-$VER"
WORK="$ROOT/reference/build/avl-exec-$VER"
AVL="$WORK/bin/avl"
PATCH="$ROOT/tools/probes/exec/patch.py"

if [ ! -x "$AVL" ] || [ "$PATCH" -nt "$AVL" ] || [ "$0" -nt "$AVL" ]; then
    rm -rf "$WORK"
    mkdir -p "$(dirname "$WORK")"
    cp -r "$SRC" "$WORK"
    python3 "$PATCH" "$WORK/src/aoper.f"
    LOG="$WORK.log"
    : > "$LOG"
    make -C "$WORK/plotlib" gfortranDP >>"$LOG" 2>&1
    make -C "$WORK/eispack" -f Makefile.gfortran >>"$LOG" 2>&1
    make -C "$WORK/bin" -f Makefile.gfortranDP avl PLTLIB="-lX11" >>"$LOG" 2>&1 \
        || { echo "error: probe build failed, see $LOG" >&2; tail -20 "$LOG" >&2; exit 1; }
fi

case "$OPT" in
    "") SUFFIX=""; SETUP="" ;;
    r|a) SUFFIX="-$OPT"; SETUP="o\n$OPT\n\n" ;;
    *) echo "error: --opt must be r or a" >&2; exit 1 ;;
esac
if [ -n "$DELDES" ]; then
    [ -z "$OPT" ] || { echo "error: --deldes and --opt go in separate runs" >&2; exit 1; }
    SUFFIX="-g"
    SETUP="de\n"
    K=1
    for V in $DELDES; do
        SETUP="$SETUP$K $V\n"
        K=$((K + 1))
    done
    SETUP="$SETUP\n"
fi
if [ -n "$SET" ]; then
    [ -n "$DELDES" ] || { echo "error: --set goes with --deldes" >&2; exit 1; }
    SETUP="$SETUP$(printf '%s' "$SET" | sed 's/;/\\n/g')\n"
fi
OUT="$ROOT/tests/data/probes/exec"
mkdir -p "$OUT"
STATUS=0
for CASE in "${CASES[@]}"; do
    RUN="$(mktemp -d)"
    cp -r "$SRC/runs/." "$RUN/"
    printf "oper\n${SETUP}1\nx\n\nquit\n" > "$RUN/keys.txt"
    set +e
    (cd "$RUN" && GFORTRAN_UNBUFFERED_ALL=y timeout 300 "$AVL" "$CASE.avl" < keys.txt > avl.log 2>&1)
    RC=$?
    set -e
    if [ "$RC" -eq 0 ] && grep -q '^ XROW' "$RUN/avl.log"; then
        grep '^ X\(STATE\|DELCON\|ROW\)' "$RUN/avl.log" > "$OUT/$CASE-1$SUFFIX.txt"
        echo "$CASE: $OUT/$CASE-1$SUFFIX.txt"
    else
        echo "$CASE: probe failed (exit $RC)" >&2
        tail -5 "$RUN/avl.log" >&2
        STATUS=1
    fi
    rm -rf "$RUN"
done
exit "$STATUS"
