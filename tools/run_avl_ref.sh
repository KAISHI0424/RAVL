#!/usr/bin/env bash
# Run the reference AVL on one sample case and save its outputs.
#
# Usage: tools/run_avl_ref.sh <case> [out-dir] [avl-version]
#   <case>       sample name in reference/avl-<version>/runs/, e.g. vanilla (for vanilla.avl)
#   [out-dir]    where to write results (default: reference/outputs/<case>)
#   [avl-version] default 3.52
#
# AVL is driven by a keystroke file. For every run case in <case>.run (or the single
# default case if there is no .run file) it executes the case and writes, in AVL's
# full-precision machine-readable format (MRF):
#   ft-<n>.txt   total forces            (OPER > FT)
#   st-<n>.txt   stability derivatives   (OPER > ST)
# If <case>.mass exists it also runs the eigenmode analysis for all cases and writes
#   eig.txt      eigenvalues             (MODE > N, W)
# plus keys.txt (the keystrokes sent) and avl.log (AVL's screen output).
#
# AVL runs in a scratch copy of runs/ so the pinned reference is never modified.
# The eigenmode command draws a root-locus plot, so an X display is needed:
# if DISPLAY is unset, AVL runs under xvfb-run (installed with apt if missing).
# Exit code: 0 on success, 1 if AVL failed or an expected output is missing.
set -euo pipefail

CASE="${1:?usage: run_avl_ref.sh <case> [out-dir] [avl-version]}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${2:-$ROOT/reference/outputs/$CASE}"
VER="${3:-3.52}"
RUNS="$ROOT/reference/avl-$VER/runs"
AVL="$ROOT/reference/build/avl-$VER/bin/avl"

[ -f "$RUNS/$CASE.avl" ] || { echo "error: $RUNS/$CASE.avl not found" >&2; exit 1; }
[ -x "$AVL" ] || { echo "error: $AVL not built; run tools/build_avl.sh $VER" >&2; exit 1; }

XRUN=()
if [ -z "${DISPLAY:-}" ]; then
    if ! command -v xvfb-run >/dev/null; then
        SUDO=""
        [ "$(id -u)" -ne 0 ] && SUDO="sudo"
        $SUDO apt-get update -qq
        $SUDO apt-get install -y -qq --no-install-recommends xvfb xauth
    fi
    XRUN=(xvfb-run -a)
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cp -r "$RUNS/." "$WORK/"
# Keep only the inputs AVL should see: a stale .eig file would change nothing,
# but remove it so W never has to answer an overwrite prompt.
rm -f "$WORK/$CASE.eig"

NCASE=1
if [ -f "$WORK/$CASE.run" ]; then
    NCASE=$(grep -c -E '^ *Run case +[0-9]+:' "$WORK/$CASE.run" || true)
    [ "$NCASE" -ge 1 ] || NCASE=1
fi
HAS_MASS=0
[ -f "$WORK/$CASE.mass" ] && HAS_MASS=1

KEYS="$WORK/keys.txt"
{
    echo "oper"
    echo "mrf"
    for ((i = 1; i <= NCASE; i++)); do
        echo "$i"
        echo "x"
        echo "ft ft-$i.txt"
        echo "st st-$i.txt"
    done
    echo ""
    if [ "$HAS_MASS" -eq 1 ]; then
        echo "mode"
        echo "0"
        echo "n"
        echo "w"
        echo "eig.txt"
        echo ""
    fi
    echo "quit"
} > "$KEYS"

set +e
(cd "$WORK" && timeout 300 "${XRUN[@]}" "$AVL" "$CASE.avl" < keys.txt > avl.log 2>&1)
RC=$?
set -e

mkdir -p "$OUT"
rm -f "$OUT"/ft-*.txt "$OUT"/st-*.txt "$OUT"/eig.txt
cp "$WORK/keys.txt" "$WORK/avl.log" "$OUT/"
STATUS=0
for ((i = 1; i <= NCASE; i++)); do
    for kind in ft st; do
        if [ -s "$WORK/$kind-$i.txt" ]; then
            cp "$WORK/$kind-$i.txt" "$OUT/"
        else
            echo "missing: $kind-$i.txt" >&2
            STATUS=1
        fi
    done
done
if [ "$HAS_MASS" -eq 1 ]; then
    if [ -s "$WORK/eig.txt" ]; then cp "$WORK/eig.txt" "$OUT/"; else echo "missing: eig.txt" >&2; STATUS=1; fi
fi
if [ "$RC" -ne 0 ]; then
    echo "AVL exited with code $RC (see $OUT/avl.log)" >&2
    STATUS=1
fi
[ "$STATUS" -eq 0 ] && echo "$CASE: $NCASE run case(s), outputs in $OUT"
exit "$STATUS"
