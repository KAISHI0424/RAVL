#!/usr/bin/env bash
# T094: the run cases AVL 3.52 saves (OPER, S: RUNSAV) after the level and
# banked flight setup (OPER's C1, TRMSET) of run case <i>, right after
# start-up (`avl <name>.avl`, which reads <name>.mass and <name>.run).
# For plane and b737, every run case; plus each case with a 30 degree bank
# and a CL of 0.6 typed into the C1 menu (B 30, C 0.6, then Return).
# Writes <name>__<i>.run and <name>__<i>-bank.run (AVL's bytes) and the
# session logs <name>__<i>.log. Needs tools/build_avl.sh first.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
AVL="$ROOT/reference/build/avl"
OUT="$ROOT/tests/data/level-flight"
R="$ROOT/reference/avl-3.52/runs"
save() { # name case tag menu-commands
    local tmp
    tmp=$(mktemp -d)
    # OPER starts on case 1; another case is selected by its number.
    local select=""
    [ "$2" = 1 ] || select="$2"$'\n'
    (cd "$R" && printf 'OPER\n%sC1\n%s\nS\n%s/x.run\n\nQUIT\n' "$select" "$4" "$tmp" |
        GFORTRAN_UNBUFFERED_ALL=y timeout 30 "$AVL" "$1.avl" > "$tmp/log" 2>&1 || true)
    cp "$tmp/x.run" "$OUT/$1__$2$3.run"
    cp "$tmp/log" "$OUT/$1__$2$3.log"
    rm -rf "$tmp"
}
for n in plane b737; do
    nrun=$(grep -c 'Run case' "$R/$n.run")
    for i in $(seq 1 "$nrun"); do
        save "$n" "$i" "" ""
        save "$n" "$i" "-bank" $'B 30\nC 0.6\n'
    done
done
