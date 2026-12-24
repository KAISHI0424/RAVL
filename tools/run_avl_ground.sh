#!/usr/bin/env bash
# T1287: record AVL's FT, FS and VM (text and MRF) for the Hershey wing of
# hers-zsym05.avl above a Z image plane at several ground heights, and in
# free air, into tests/data/ground-effect/<variant>/.
#
# Usage: tools/run_avl_ground.sh [avl-version]
# Variants: z025, z050, z100 (iZsym 1, Zsym -0.25, -0.5, -1.0) and free
# (iZsym 0). Each is hers-zsym05.avl with only its third line changed
# (written as <variant>.avl next to the outputs). T1597: the same for bd.avl
# (a wing, a tail and a fuselage; inches) at alpha 4 deg, without its run
# file: bd-z15, bd-z30 (Zsym -15, -30) and bd-free. Exit code: 0 on success,
# 1 if AVL failed or an expected output is missing or empty.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VER="${1:-3.52}"
RUNS="$ROOT/reference/avl-$VER/runs"
AVL="$ROOT/reference/build/avl-$VER/bin/avl"
OUT="$ROOT/tests/data/ground-effect"
[ -x "$AVL" ] || { echo "error: $AVL not built; run tools/build_avl.sh $VER" >&2; exit 1; }

declare -A LINE3=(
    [z025]="0     1     -0.25       !   iYsym  iZsym  Zsym"
    [z050]="0     1     -0.5        !   iYsym  iZsym  Zsym"
    [z100]="0     1     -1.0        !   iYsym  iZsym  Zsym"
    [bd-z15]="0      1      -15.0      iYsym  iZsym  Zsym"
    [bd-z30]="0      1      -30.0      iYsym  iZsym  Zsym"
    [bd-free]="0      0      0.0        iYsym  iZsym  Zsym"
    [free]="0     0     0.0         !   iYsym  iZsym  Zsym"
)
STATUS=0
for v in z025 z050 z100 free bd-z15 bd-z30 bd-free; do
    WORK="$(mktemp -d)"
    SAMPLE=hers-zsym05 STATE='1'
    case "$v" in
        bd-*)
            SAMPLE=bd STATE='a a 4'
            # The sections and the body it names.
            cp "$RUNS"/*.dat "$WORK/"
            ;;
    esac
    awk -v l="${LINE3[$v]}" 'NR == 3 { print l; next } { print }' "$RUNS/$SAMPLE.avl" > "$WORK/$v.avl"
    printf "oper\n$STATE\n"'x\nft text-ft.txt\nfs text-fs.txt\nvm text-vm.txt\nmrf\nft mrf-ft.txt\nfs mrf-fs.txt\nvm mrf-vm.txt\n\nquit\n' > "$WORK/keys.txt"
    set +e
    (cd "$WORK" && GFORTRAN_UNBUFFERED_ALL=y timeout 300 "$AVL" "$v.avl" < keys.txt > avl.log 2>&1)
    RC=$?
    set -e
    mkdir -p "$OUT/$v"
    cp "$WORK/$v.avl" "$WORK/keys.txt" "$OUT/$v/"
    for f in text-ft text-fs text-vm mrf-ft mrf-fs mrf-vm; do
        if [ -s "$WORK/$f.txt" ]; then
            cp "$WORK/$f.txt" "$OUT/$v/$f.txt"
        else
            echo "missing: $v/$f.txt" >&2
            STATUS=1
        fi
    done
    [ "$RC" -eq 0 ] || { echo "$v: AVL exited with $RC" >&2; STATUS=1; }
    rm -rf "$WORK"
done
exit "$STATUS"
