#!/usr/bin/env bash
# Run the reference AVL on one sample case and save what its other OPER
# output commands print, for the first run case (T360).
#
# Usage: tools/run_avl_commands.sh <case> [out-dir] [avl-version]
#   <case>        sample name in reference/avl-<version>/runs/, e.g. vanilla
#   [out-dir]     where to write results (default: reference/outputs/<case>)
#   [avl-version] default 3.52
#
# tools/run_avl_ref.sh saves FT and ST of every run case in AVL's
# machine-readable format (MRF). This script runs a second, separate AVL
# session, so those files and their keys.txt stay as they are. It executes
# run case 1 and writes
#   <out-dir>/text/<cmd>-1.txt   the command's output as AVL prints it, for
#                                ft fn fs fsb fe fb hm vm cn st sm sb
#   <out-dir>/mrf/<cmd>-1.txt    the same in MRF (full precision), for the
#                                commands run_avl_ref.sh does not save:
#                                fn fs fe fb hm vm cn sm sb
#   <out-dir>/text/keys.txt      the keystrokes sent
#   <out-dir>/text/avl.log       AVL's screen output
# FSB has no MRF form. Exit code: 0 on success, 1 if AVL failed or an
# expected output is missing or empty.
set -euo pipefail

CASE="${1:?usage: run_avl_commands.sh <case> [out-dir] [avl-version]}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${2:-$ROOT/reference/outputs/$CASE}"
VER="${3:-3.52}"
RUNS="$ROOT/reference/avl-$VER/runs"
AVL="$ROOT/reference/build/avl-$VER/bin/avl"

[ -f "$RUNS/$CASE.avl" ] || { echo "error: $RUNS/$CASE.avl not found" >&2; exit 1; }
[ -x "$AVL" ] || { echo "error: $AVL not built; run tools/build_avl.sh $VER" >&2; exit 1; }

TEXT_CMDS=(ft fn fs fsb fe fb hm vm cn st sm sb)
MRF_CMDS=(fn fs fe fb hm vm cn sm sb)

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cp -r "$RUNS/." "$WORK/"

KEYS="$WORK/keys.txt"
{
    echo "oper"
    echo "1"
    echo "x"
    for c in "${TEXT_CMDS[@]}"; do
        echo "$c text-$c-1.txt"
    done
    echo "mrf"
    for c in "${MRF_CMDS[@]}"; do
        echo "$c mrf-$c-1.txt"
    done
    echo ""
    echo "quit"
} > "$KEYS"

set +e
(cd "$WORK" && GFORTRAN_UNBUFFERED_ALL=y timeout 300 "$AVL" "$CASE.avl" < keys.txt > avl.log 2>&1)
RC=$?
set -e

mkdir -p "$OUT/text" "$OUT/mrf"
for c in "${TEXT_CMDS[@]}"; do rm -f "$OUT/text/$c-1.txt"; done
for c in "${MRF_CMDS[@]}"; do rm -f "$OUT/mrf/$c-1.txt"; done
cp "$WORK/keys.txt" "$WORK/avl.log" "$OUT/text/"
STATUS=0
for c in "${TEXT_CMDS[@]}"; do
    if [ -s "$WORK/text-$c-1.txt" ]; then
        cp "$WORK/text-$c-1.txt" "$OUT/text/$c-1.txt"
    else
        echo "missing: text/$c-1.txt" >&2
        STATUS=1
    fi
done
for c in "${MRF_CMDS[@]}"; do
    if [ -s "$WORK/mrf-$c-1.txt" ]; then
        cp "$WORK/mrf-$c-1.txt" "$OUT/mrf/$c-1.txt"
    else
        echo "missing: mrf/$c-1.txt" >&2
        STATUS=1
    fi
done
if [ "$RC" -ne 0 ]; then
    echo "AVL exited with code $RC (see $OUT/text/avl.log)" >&2
    STATUS=1
fi
[ "$STATUS" -eq 0 ] && echo "$CASE: command outputs in $OUT/text and $OUT/mrf"
exit "$STATUS"
