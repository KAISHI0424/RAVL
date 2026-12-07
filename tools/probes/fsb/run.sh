#!/usr/bin/env bash
# FSB probe (T714): AVL's OUTSTRPB (the FSB command, strip forces in body
# axes) has no machine-readable form, and its text prints G12.5. This
# script builds a copy of the pinned AVL whose OUTSTRPB prints every real
# number in ES23.15E3 (tools/probes/fsb/patch.py changes only its FORMAT
# statements), runs the same session as tools/run_avl_commands.sh for run
# case 1 (OPER, case 1, X, FSB) and saves the listing as
#   reference/outputs/<case>/probe/fsb-1.txt
#
# Usage: tools/probes/fsb/run.sh <case>... [--ver 3.52]
#   e.g. tools/probes/fsb/run.sh vanilla plane bd b737 testdes supra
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
WORK="$ROOT/reference/build/avl-fsb-$VER"
AVL="$WORK/bin/avl"
PATCH="$ROOT/tools/probes/fsb/patch.py"

if [ ! -x "$AVL" ] || [ "$PATCH" -nt "$AVL" ] || [ "$0" -nt "$AVL" ]; then
    rm -rf "$WORK"
    mkdir -p "$(dirname "$WORK")"
    cp -r "$SRC" "$WORK"
    python3 "$PATCH" "$WORK/src/aoutput.f"
    LOG="$WORK.log"
    : > "$LOG"
    make -C "$WORK/plotlib" gfortranDP >>"$LOG" 2>&1
    make -C "$WORK/eispack" -f Makefile.gfortran >>"$LOG" 2>&1
    make -C "$WORK/bin" -f Makefile.gfortranDP avl PLTLIB="-lX11" >>"$LOG" 2>&1 \
        || { echo "error: probe build failed, see $LOG" >&2; tail -20 "$LOG" >&2; exit 1; }
fi

STATUS=0
for CASE in "${CASES[@]}"; do
    RUN="$(mktemp -d)"
    cp -r "$SRC/runs/." "$RUN/"
    printf 'oper\n1\nx\nfsb probe-fsb.txt\n\nquit\n' > "$RUN/keys.txt"
    set +e
    (cd "$RUN" && GFORTRAN_UNBUFFERED_ALL=y timeout 300 "$AVL" "$CASE.avl" < keys.txt > avl.log 2>&1)
    RC=$?
    set -e
    OUT="$ROOT/reference/outputs/$CASE/probe"
    if [ "$RC" -eq 0 ] && [ -s "$RUN/probe-fsb.txt" ]; then
        mkdir -p "$OUT"
        cp "$RUN/probe-fsb.txt" "$OUT/fsb-1.txt"
        echo "$CASE: $OUT/fsb-1.txt"
    else
        echo "$CASE: probe failed (exit $RC)" >&2
        tail -5 "$RUN/avl.log" >&2
        STATUS=1
    fi
    rm -rf "$RUN"
done
exit "$STATUS"
