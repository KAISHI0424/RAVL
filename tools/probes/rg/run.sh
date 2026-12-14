#!/usr/bin/env bash
# Build the EISPACK RG probe (tools/probes/rg/rg.f, T1018) against the
# reference build's libeispack.a and run it on the matrices of
# tests/data/probes/rg/matrices.txt, writing tests/data/probes/rg/rg.txt.
#
# Usage: tools/probes/rg/run.sh [avl-version]
set -euo pipefail

VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
LIB="$ROOT/reference/build/avl-$VER/eispack/libeispack.a"
OUT="$ROOT/reference/build/rgprobe"
DATA="$ROOT/tests/data/probes/rg"
command -v gfortran >/dev/null || { echo "error: gfortran not found (run tools/build_avl.sh first)" >&2; exit 1; }
[ -f "$LIB" ] || { echo "error: $LIB not found (run tools/build_avl.sh first)" >&2; exit 1; }
mkdir -p "$OUT"
gfortran -O2 -fomit-frame-pointer "$ROOT/tools/probes/rg/rg.f" "$LIB" -o "$OUT/rg"
"$OUT/rg" < "$DATA/matrices.txt" > "$DATA/rg.txt"
echo "wrote $DATA/rg.txt ($(grep -c listing "$DATA/rg.txt") matrices)"
