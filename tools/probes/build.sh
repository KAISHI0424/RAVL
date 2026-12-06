#!/usr/bin/env bash
# Build the Fortran probe programs in tools/probes/src/ against the pinned AVL source.
#
# Usage: tools/probes/build.sh [avl-version]      (default: 3.52)
#
# Each probe is a small Fortran driver, tools/probes/src/<name>.f90 (or <name>.f
# in fixed form, for probes that INCLUDE AVL.INC's common blocks), that calls
# AVL routines and prints their results. Its first lines name the AVL source
# files it needs, for example:
#     ! needs: sgutil.f
# Probes are compiled with the same flags as the reference AVL build
# (gfortran -O -fomit-frame-pointer -fdefault-real-8), so they compute exactly
# what AVL computes. Files that the AVL Makefile compiles without
# -fdefault-real-8 (the bundled LAPACK, matrix-lapacksubs.f) are named on a
#     ! needs-nodp: matrix-lapacksubs.f
# line instead, and compiled without it. Executables go to reference/build/probes/ (git-ignored).
set -euo pipefail

VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
AVLSRC="$ROOT/reference/avl-$VER/src"
OUT="$ROOT/reference/build/probes"
FFLAGS=(-O -fomit-frame-pointer -fdefault-real-8)
FFLAGS_NODP=(-O -fomit-frame-pointer)

[ -d "$AVLSRC" ] || { echo "error: $AVLSRC not found" >&2; exit 1; }
command -v gfortran >/dev/null || { echo "error: gfortran not found (run tools/build_avl.sh first)" >&2; exit 1; }

mkdir -p "$OUT"
for src in "$ROOT"/tools/probes/src/*.f90 "$ROOT"/tools/probes/src/*.f; do
    [ -e "$src" ] || continue
    name="$(basename "$src")"
    name="${name%.*}"
    needs="$(sed -n 's/^! needs: *//p' "$src" | tr ',' ' ')"
    files=()
    for f in $needs; do
        [ -f "$AVLSRC/$f" ] || { echo "error: $name needs $f, not found in $AVLSRC" >&2; exit 1; }
        files+=("$AVLSRC/$f")
    done
    nodp="$(sed -n 's/^! needs-nodp: *//p' "$src" | tr ',' ' ')"
    work="$OUT/$name.build"
    rm -rf "$work"
    mkdir -p "$work"
    objs=()
    for f in $nodp; do
        [ -f "$AVLSRC/$f" ] || { echo "error: $name needs $f, not found in $AVLSRC" >&2; exit 1; }
        (cd "$work" && gfortran "${FFLAGS_NODP[@]}" -c "$AVLSRC/$f")
        objs+=("$work/${f%.*}.o")
    done
    (cd "$work" && gfortran "${FFLAGS[@]}" -I"$AVLSRC" -o "$OUT/$name" "${files[@]}" "$src" ${objs[@]+"${objs[@]}"})
    rm -rf "$work"
    echo "built $name"
done
