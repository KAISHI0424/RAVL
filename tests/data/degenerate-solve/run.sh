#!/usr/bin/env bash
# T346: run AVL 3.52 itself on the degenerate-geometry scenarios and keep
# its strip and vortex counts and the FT block at alpha 5 deg (OPER, A A 5,
# X) in <name>.ft.txt. Needs the reference build (tools/build_avl.sh).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
AVL="$ROOT/reference/build/avl-3.52/bin/avl"
cd "$HERE"
for f in zw dup dup2; do
  log=$(printf 'oper\na a 5\nx\n\n\nquit\n' | GFORTRAN_UNBUFFERED_ALL=y timeout 60 "$AVL" "$f.avl" 2>&1)
  {
    printf '%s\n' "$log" | grep -E '^ +[0-9]+ (Strips|Vortices)$'
    printf '%s\n' "$log" | sed -n '/Vortex Lattice Output -- Total Forces/,/| Plane/p'
  } > "$f.ft.txt"
done
