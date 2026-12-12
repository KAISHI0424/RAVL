#!/usr/bin/env bash
# Build the stage-time probe (tools/probes/stagetime/stagetime.f, T996)
# against the pinned AVL sources with the reference build's flags, and run
# it on one sample.
#
# Usage: tools/probes/stagetime/run.sh <case> [nrep] [avl-version]
#   prints the wall and CPU seconds of each solver stage of
#   reference/avl-<version>/runs/<case>.avl (GAMSUM, VELSUM, AERO per call,
#   averaged over nrep calls, default 20).
set -euo pipefail

CASE="$1"
NREP="${2:-20}"
VER="${3:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
AVLSRC="$ROOT/reference/avl-$VER/src"
OUT="$ROOT/reference/build/stagetime"
SRC="$ROOT/tools/probes/stagetime/stagetime.f"
command -v gfortran >/dev/null || { echo "error: gfortran not found (run tools/build_avl.sh first)" >&2; exit 1; }
mkdir -p "$OUT"
if [ ! -x "$OUT/stagetime" ] || [ "$SRC" -nt "$OUT/stagetime" ]; then
    needs="$(sed -n 's/^! needs: *//p' "$SRC" | tr ',' ' ')"
    nodp="$(sed -n 's/^! needs-nodp: *//p' "$SRC" | tr ',' ' ')"
    files=()
    for f in $needs; do files+=("$AVLSRC/$f"); done
    objs=()
    # The bundled LAPACK is compiled without -fdefault-real-8, as the
    # reference Makefile does.
    for f in $nodp; do
        (cd "$OUT" && gfortran -O -fomit-frame-pointer -c "$AVLSRC/$f")
        objs+=("$OUT/${f%.*}.o")
    done
    (cd "$OUT" && gfortran -O -fomit-frame-pointer -fdefault-real-8 -I"$AVLSRC" \
        -o "$OUT/stagetime" "${files[@]}" "$SRC" "${objs[@]}")
fi
if [[ "$CASE" == */* ]]; then
    cd "$(dirname "$CASE")"
    CASE="$(basename "$CASE")"
else
    cd "$ROOT/reference/avl-$VER/runs"
fi
GFORTRAN_UNBUFFERED_ALL=y "$OUT/stagetime" "$CASE.avl" "$NREP"
