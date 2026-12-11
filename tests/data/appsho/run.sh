#!/usr/bin/env bash
# T294: run AVL 3.52 itself (LOAD <avl>, MASS <mass>, QUIT) on two scenario
# mass files with long unit names (from ../avl-quirks/mass-units: n33, a
# 33-byte inertia unit; n36, a 32-byte mass unit) and two geometries
# (../avl-quirks/latin1-mass/c02_ascii.avl, a flat wing; the sample
# vanilla.avl, with a fin and YDUPLICATE images), and keep the
# "Apparent mass, inertia" block APPSHO prints (from that line to the
# Izz line) in <avl>-<mass>.txt, as bytes. Needs the reference build
# (tools/build_avl.sh).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
AVL="$ROOT/reference/build/avl-3.52/bin/avl"
MU="$ROOT/tests/data/avl-quirks/mass-units"
for geo in "$ROOT/tests/data/avl-quirks/latin1-mass/c02_ascii.avl" "$ROOT/reference/avl-3.52/runs/vanilla.avl"; do
  for m in n33_inertia_33_bytes n36_long_mass_unit; do
    out="$HERE/$(basename "$geo" .avl)-$m.txt"
    (cd "$(dirname "$geo")" &&
      printf 'LOAD %s\nMASS %s\nQUIT\n' "$(basename "$geo")" "$MU/$m.mass" |
      GFORTRAN_UNBUFFERED_ALL=y timeout 60 "$AVL" 2>&1) |
      sed -n '/^ Apparent mass, inertia$/,/^           Izz /p' > "$out"
  done
done
