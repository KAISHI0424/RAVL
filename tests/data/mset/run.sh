#!/usr/bin/env bash
# T058: the run cases AVL 3.52 saves (OPER, S: RUNSAV) after `MSET i`
# (MASPUT) right after start-up (`avl <name>.avl`, which reads <name>.mass
# and <name>.run). For every sample with both a .mass and a .run file
# (MSET 0, and MSET 3 where there are 3 or more cases) and every scenario
# in cases/ (MSET 0, 2 and 9). Writes <folder>__<name>__<i>.run, AVL's
# bytes. Needs tools/build_avl.sh first.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
AVL="$ROOT/reference/build/avl"
OUT="$ROOT/tests/data/mset"
save() { # dir name prefix index
    local tmp
    tmp=$(mktemp -d)
    (cd "$1" && printf 'MSET %s\nOPER\nS\n%s/x.run\n\nQUIT\n' "$4" "$tmp" |
        GFORTRAN_UNBUFFERED_ALL=y timeout 30 "$AVL" "$2.avl" > "$tmp/log" 2>&1 || true)
    cp "$tmp/x.run" "$OUT/$3__$2__$4.run"
    rm -rf "$tmp"
}
R="$ROOT/reference/avl-3.52/runs"
for m in "$R"/*.mass; do
    n=$(basename "$m" .mass)
    [ -f "$R/$n.run" ] || continue
    save "$R" "$n" runs 0
    [ "$(grep -c 'Run case' "$R/$n.run")" -ge 3 ] && save "$R" "$n" runs 3
done
for a in "$OUT"/cases/*.avl; do
    for i in 0 2 9; do save "$OUT/cases" "$(basename "$a" .avl)" cases "$i"; done
done
