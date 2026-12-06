#!/usr/bin/env bash
# Build the geometry dump (tools/geomdump/geomdump.f) against the pinned AVL
# sources with the reference build's flags, and run it on one sample.
#
# Usage: tools/geomdump/run.sh <case> [avl-version]    (default: 3.52)
#   writes the dump of reference/avl-<version>/runs/<case>.avl to stdout.
set -euo pipefail

CASE="$1"
VER="${2:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
AVLSRC="$ROOT/reference/avl-$VER/src"
OUT="$ROOT/reference/build/geomdump"
SRC="$ROOT/tools/geomdump/geomdump.f"
command -v gfortran >/dev/null || { echo "error: gfortran not found (run tools/build_avl.sh first)" >&2; exit 1; }
mkdir -p "$OUT"
if [ ! -x "$OUT/geomdump" ] || [ "$SRC" -nt "$OUT/geomdump" ]; then
    needs="$(sed -n 's/^! needs: *//p' "$SRC" | tr ',' ' ')"
    files=()
    for f in $needs; do files+=("$AVLSRC/$f"); done
    (cd "$OUT" && gfortran -O -fomit-frame-pointer -fdefault-real-8 -I"$AVLSRC" \
        -o "$OUT/geomdump" "${files[@]}" "$SRC" 2>/dev/null)
fi
cd "$ROOT/reference/avl-$VER/runs"
GFORTRAN_UNBUFFERED_ALL=y "$OUT/geomdump" "$CASE.avl"
