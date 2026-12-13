#!/usr/bin/env bash
# Build the solver dump (tools/solverdump/solverdump.f, T077) against the
# pinned AVL sources with the reference build's flags, and run it on one
# sample.
#
# Usage: tools/solverdump/run.sh <case> [avl-version]    (default: 3.52)
#   writes the dump of reference/avl-<version>/runs/<case>.avl to stdout.
#   A <case> with a slash is a path to an .avl file elsewhere (without
#   the .avl): the dump runs in that file's folder (T363's Mach copies in
#   tests/data/machdumps).
set -euo pipefail

CASE="$1"
VER="${2:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
AVLSRC="$ROOT/reference/avl-$VER/src"
OUT="$ROOT/reference/build/solverdump"
SRC="$ROOT/tools/solverdump/solverdump.f"
command -v gfortran >/dev/null || { echo "error: gfortran not found (run tools/build_avl.sh first)" >&2; exit 1; }
mkdir -p "$OUT"
if [ ! -x "$OUT/solverdump" ] || [ "$SRC" -nt "$OUT/solverdump" ]; then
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
        -o "$OUT/solverdump" "${files[@]}" "$SRC" "${objs[@]}")
fi
if [[ "$CASE" == */* ]]; then
    cd "$(dirname "$CASE")"
    CASE="$(basename "$CASE")"
else
    cd "$ROOT/reference/avl-$VER/runs"
fi
GFORTRAN_UNBUFFERED_ALL=y "$OUT/solverdump" "$CASE.avl"
