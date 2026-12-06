#!/usr/bin/env bash
# Write the geometry dump (tools/geomdump, T183-T300) of every sample to
# reference/outputs/<case>/geom.txt: AVL 3.52's own INPUT and ENCALC, the
# strip, vortex, normal, control-gain and body arrays with 17 digits.
#
# Usage: tools/gen_geom_dumps.sh [avl-version]    (default: 3.52)
# Needs gfortran (tools/build_avl.sh installs it). A sample whose dump fails
# is listed on stderr and makes the script exit 1.
set -euo pipefail

VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/reference/outputs"
status=0
for dir in "$OUT"/*/; do
    case="$(basename "$dir")"
    [ -f "$ROOT/reference/avl-$VER/runs/$case.avl" ] || continue
    if ! timeout 120 "$ROOT/tools/geomdump/run.sh" "$case" "$VER" > "$dir/geom.txt.new"; then
        echo "geomdump failed: $case" >&2
        status=1
        continue
    fi
    mv "$dir/geom.txt.new" "$dir/geom.txt"
done
exit $status
