#!/usr/bin/env bash
# T059: the run cases AVL 3.52 saves (OPER, S: RUNSAV) right after start-up
# (`avl <name>.avl`, which reads <name>.mass and <name>.run), for every
# sample with a .run file and every tests/data/run-bytes scenario AVL reads
# without an error. Writes tests/data/runsav/<folder>__<name>.run, AVL's bytes.
# Needs tools/build_avl.sh first.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
AVL="$ROOT/reference/build/avl"
OUT="$ROOT/tests/data/runsav"
save() { # folder name prefix
    local tmp
    tmp=$(mktemp -d)
    (cd "$1" && printf 'OPER\nS\n%s/x.run\n\nQUIT\n' "$tmp" |
        GFORTRAN_UNBUFFERED_ALL=y timeout 30 "$AVL" "$2.avl" > "$tmp/log" 2>&1 || true)
    if grep -q 'Internal run case defaults used' "$tmp/log"; then
        echo "skip $3__$2 (AVL used its defaults)"
    else
        cp "$tmp/x.run" "$OUT/$3__$2.run"
    fi
    rm -rf "$tmp"
}
for r in "$ROOT"/reference/avl-3.52/runs/*.run; do
    n=$(basename "$r" .run)
    [ -f "${r%.run}.avl" ] && save "$ROOT/reference/avl-3.52/runs" "$n" runs
done
for r in "$ROOT"/tests/data/run-bytes/*.run; do
    save "$ROOT/tests/data/run-bytes" "$(basename "$r" .run)" run-bytes
done
