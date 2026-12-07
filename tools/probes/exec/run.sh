#!/usr/bin/env bash
# EXEC probe (T334): builds a copy of the pinned AVL whose EXEC prints its
# Newton system at every iteration (tools/probes/exec/patch.py adds only
# print statements), runs OPER, run case 1, X for each sample, and saves
# the printed lines (XSTATE, XDELCON, XROW) as
#   tests/data/probes/exec/<case>-1.txt
#
# Usage: tools/probes/exec/run.sh <case>... [--ver 3.52]
#   e.g. tools/probes/exec/run.sh vanilla plane bd b737 testdes supra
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

OUT="$ROOT/tests/data/probes/exec"
mkdir -p "$OUT"
STATUS=0
for CASE in "${CASES[@]}"; do
    RUN="$(mktemp -d)"
    cp -r "$SRC/runs/." "$RUN/"
    printf 'oper\n1\nx\n\nquit\n' > "$RUN/keys.txt"
    set +e
    (cd "$RUN" && GFORTRAN_UNBUFFERED_ALL=y timeout 300 "$AVL" "$CASE.avl" < keys.txt > avl.log 2>&1)
    RC=$?
    set -e
    if [ "$RC" -eq 0 ] && grep -q '^ XROW' "$RUN/avl.log"; then
        grep '^ X\(STATE\|DELCON\|ROW\)' "$RUN/avl.log" > "$OUT/$CASE-1.txt"
        echo "$CASE: $OUT/$CASE-1.txt"
    else
        echo "$CASE: probe failed (exit $RC)" >&2
        tail -5 "$RUN/avl.log" >&2
        STATUS=1
    fi
    rm -rf "$RUN"
done
exit "$STATUS"
