#!/usr/bin/env bash
# Record AVL's variable/constraint table after 'LOAD <file>' then 'OPER' (T273)
# for every sample (runs/) and scenario file (tests/data/avl-quirks/), into
# tests/data/oper-controls.txt: '== <path>' then the lines AVL printed from
# '  variable          constraint' through the closing '  ------------' line
# (no lines: AVL did not get there; 5 s timeout). The names are AVL's bytes.
#
# Usage: tools/gen_oper_controls.sh [avl-version]     (default: 3.52)
set -uo pipefail
VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
AVL="$ROOT/reference/build/avl-$VER/bin/avl"
OUT="$ROOT/tests/data/oper-controls.txt"
one() {
    local dir="$1" file="$2" key="$3"
    echo "== $key"
    (cd "$dir" && printf 'LOAD %s\nOPER\n\nQUIT\n' "$file" \
        | GFORTRAN_UNBUFFERED_ALL=y timeout 5 "$AVL" 2>&1 \
        | awk '/^  variable          constraint/{on=1} on{print} on&&/^  ------------      -/{n++; if(n==2) exit}')
}
{
    echo "# AVL $VER's variable/constraint table after 'LOAD <file>' then 'OPER' (tools/gen_oper_controls.sh, T273)."
    for f in "$ROOT/reference/avl-$VER/runs/"*.avl; do
        one "$(dirname "$f")" "$(basename "$f")" "runs/$(basename "$f")"
    done
    find "$ROOT/tests/data/avl-quirks" -name '*.avl' | LC_ALL=C sort | while read -r f; do
        one "$(dirname "$f")" "$(basename "$f")" "${f#"$ROOT/tests/data/avl-quirks/"}"
    done
} > "$OUT"
echo "wrote $OUT ($(grep -c '^== ' "$OUT") files)"
