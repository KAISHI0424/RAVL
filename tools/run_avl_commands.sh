#!/usr/bin/env bash
# Run the reference AVL on one sample case and save what its other OPER
# output commands print, for the first run case (T360).
#
# Usage: tools/run_avl_commands.sh <case> [out-dir] [avl-version] [state]
#   <case>        sample name in reference/avl-<version>/runs/, e.g. vanilla
#   [out-dir]     where to write results (default: reference/outputs/<case>)
#   [avl-version] default 3.52
#   [state]       1 (default): run case 1 as the run file sets it up.
#                 s: run case 1 set to a sideslipped, rolling and yawing
#                 state (T390): alpha 4, beta 4 deg, pb/2V 0.05, qc/2V 0,
#                 rb/2V 0.03, every control 0 but the rudder at 5 deg, all
#                 set directly (no trim). Its files end in -s instead of -1,
#                 and it also saves FT and ST in MRF (no main session has
#                 that state); keys and log go to text/keys-s.txt and
#                 text/avl-s.log.
#                 2: run case 2 as the run file sets it up (T727), in a
#                 session of its own (so the bodies' setup is built for
#                 case 2, not carried over from case 1). Its files end in
#                 -2; FT and ST are saved in MRF too; keys and log go to
#                 text/keys-2.txt and text/avl-2.log.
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
STATE="${4:-1}"
RUNS="$ROOT/reference/avl-$VER/runs"
AVL="$ROOT/reference/build/avl-$VER/bin/avl"

[ -f "$RUNS/$CASE.avl" ] || { echo "error: $RUNS/$CASE.avl not found" >&2; exit 1; }
[ -x "$AVL" ] || { echo "error: $AVL not built; run tools/build_avl.sh $VER" >&2; exit 1; }

TEXT_CMDS=(ft fn fs fsb fe fb hm vm cn st sm sb)
MRF_CMDS=(fn fs fe fb hm vm cn sm sb)
case "$STATE" in
    1) SETUP=(); KEYNAME=keys.txt; LOGNAME=avl.log ;;
    2)
        MRF_CMDS=(ft st "${MRF_CMDS[@]}")
        SETUP=(); KEYNAME=keys-2.txt; LOGNAME=avl-2.log ;;
    s)
        MRF_CMDS=(ft st "${MRF_CMDS[@]}")
        # Controls in the order the file declares them; the rudder at 5 deg.
        mapfile -t CONTROLS < <(awk 'prev == "CONTROL" { print $1 } { prev = $1 }' "$RUNS/$CASE.avl" | awk '!seen[$0]++')
        SETUP=("a a 4" "b b 4" "r r 0.05" "p p 0" "y y 0.03")
        for k in "${!CONTROLS[@]}"; do
            n=$((k + 1))
            if [ "${CONTROLS[$k]}" = rudder ]; then v=5; else v=0; fi
            SETUP+=("d$n d$n $v")
        done
        KEYNAME=keys-s.txt; LOGNAME=avl-s.log ;;
    *) echo "error: state must be 1, 2 or s" >&2; exit 1 ;;
esac

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cp -r "$RUNS/." "$WORK/"

KEYS="$WORK/keys.txt"
{
    echo "oper"
    if [ "$STATE" = 2 ]; then echo "2"; else echo "1"; fi
    for line in "${SETUP[@]}"; do
        echo "$line"
    done
    echo "x"
    for c in "${TEXT_CMDS[@]}"; do
        echo "$c text-$c-$STATE.txt"
    done
    echo "mrf"
    for c in "${MRF_CMDS[@]}"; do
        echo "$c mrf-$c-$STATE.txt"
    done
    echo ""
    echo "quit"
} > "$KEYS"

set +e
(cd "$WORK" && GFORTRAN_UNBUFFERED_ALL=y timeout 300 "$AVL" "$CASE.avl" < keys.txt > avl.log 2>&1)
RC=$?
set -e

mkdir -p "$OUT/text" "$OUT/mrf"
for c in "${TEXT_CMDS[@]}"; do rm -f "$OUT/text/$c-$STATE.txt"; done
for c in "${MRF_CMDS[@]}"; do rm -f "$OUT/mrf/$c-$STATE.txt"; done
cp "$WORK/keys.txt" "$OUT/text/$KEYNAME"
cp "$WORK/avl.log" "$OUT/text/$LOGNAME"
STATUS=0
for c in "${TEXT_CMDS[@]}"; do
    if [ -s "$WORK/text-$c-$STATE.txt" ]; then
        cp "$WORK/text-$c-$STATE.txt" "$OUT/text/$c-$STATE.txt"
    else
        echo "missing: text/$c-$STATE.txt" >&2
        STATUS=1
    fi
done
for c in "${MRF_CMDS[@]}"; do
    if [ -s "$WORK/mrf-$c-$STATE.txt" ]; then
        cp "$WORK/mrf-$c-$STATE.txt" "$OUT/mrf/$c-$STATE.txt"
    else
        echo "missing: mrf/$c-$STATE.txt" >&2
        STATUS=1
    fi
done
if [ "$RC" -ne 0 ]; then
    echo "AVL exited with code $RC (see $OUT/text/$LOGNAME)" >&2
    STATUS=1
fi
[ "$STATUS" -eq 0 ] && echo "$CASE: command outputs in $OUT/text and $OUT/mrf"
exit "$STATUS"
