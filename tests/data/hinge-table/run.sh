#!/usr/bin/env bash
# T358: AVL 3.52's hinge-moment table (OPER > HM) for vanilla's first run
# case with the run case's velocity and density both set to 1 (OPER > M),
# which makes AVL leave the Moment column out. The reference outputs
# (reference/outputs/<case>/text/hm-1.txt) all have the column.
# Writes vanilla-unit.hm.txt (the table) and vanilla-unit.hm.mrf.txt (the
# same session's hinge moments in full precision). Needs the reference
# build (tools/build_avl.sh).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
AVL="$ROOT/reference/build/avl-3.52/bin/avl"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cp -r "$ROOT/reference/avl-3.52/runs/." "$WORK/"
(cd "$WORK" && printf 'oper\n1\nm\nv 1\nd 1\n\nx\nhm hm.txt\nmrf\nhm hm-mrf.txt\n\nquit\n' \
    | GFORTRAN_UNBUFFERED_ALL=y timeout 60 "$AVL" vanilla.avl > avl.log 2>&1)
cp "$WORK/hm.txt" "$HERE/vanilla-unit.hm.txt"
cp "$WORK/hm-mrf.txt" "$HERE/vanilla-unit.hm.mrf.txt"
