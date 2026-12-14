#!/usr/bin/env bash
# T750: the run cases AVL 3.52 saves (OPER, S: RUNSAV) after executing every
# run case in order (OPER, then 1, X, 2, X, ...), for every sample with a .run
# file that AVL reads. EXEC stores each converged case's alpha, beta, rates
# and CL in its PARVAL, so the saved file shows them. Writes
# tests/data/runsav-x/<name>.run, AVL's bytes.
# Needs tools/build_avl.sh first.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
AVL="$ROOT/reference/build/avl"
OUT="$ROOT/tests/data/runsav-x"
RUNS="$ROOT/reference/avl-3.52/runs"
for r in "$RUNS"/*.run; do
    n=$(basename "$r" .run)
    [ -f "$RUNS/$n.avl" ] || continue
    ncase=$(grep -c -E '^ *Run case +[0-9]+:' "$r" || true)
    [ "$ncase" -ge 1 ] || continue
    tmp=$(mktemp -d)
    {
        echo "OPER"
        for ((i = 1; i <= ncase; i++)); do
            echo "$i"
            echo "X"
        done
        echo "S"
        echo "$tmp/x.run"
        echo ""
        echo "QUIT"
    } > "$tmp/keys"
    (cd "$RUNS" && GFORTRAN_UNBUFFERED_ALL=y timeout 120 "$AVL" "$n.avl" < "$tmp/keys" > "$tmp/log" 2>&1 || true)
    if grep -q 'Internal run case defaults used' "$tmp/log" || [ ! -s "$tmp/x.run" ]; then
        echo "skip $n"
    else
        cp "$tmp/x.run" "$OUT/$n.run"
        echo "$n: $ncase cases"
    fi
    rm -rf "$tmp"
done
