#!/usr/bin/env bash
# Write the solver dump (tools/solverdump, T077) of the solver samples to
# reference/outputs/<case>/solver.txt: AVL 3.52's normalwash AIC matrix as
# SETUP assembles it and GUCALC's unit-solution circulations, 17 digits.
# The samples are volar_testdata::SOLVER_CASES, VISCOUS_CASES and
# EXTRA_SOLVER_CASES.
#
# Usage: tools/gen_solver_dumps.sh [avl-version]    (default: 3.52)
# Needs gfortran (tools/build_avl.sh installs it). A sample whose dump fails
# is listed on stderr and makes the script exit 1. The dumps' sizes are pinned
# in crates/volar-testdata/tests/reference_sizes.rs (T824): update them there.
set -euo pipefail

VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/reference/outputs"
status=0
# The viscous-drag samples (CDCL polars, T085) follow the solver samples.
# Then the samples without trim of T815, T816 and T817 (EXTRA_SOLVER_CASES).
for case in vanilla plane bd b737 testdes supra testcdcl-section testcdcl_surface \
    btest btest2 circle ellip ellip2 h0 h05 h10 h20 har hers hers-zimg05 hers-zsym05 \
    hershey sample square sub sweeptest test vanilla2 wing \
    asond asondnaca al allegro h03 suprabad longwing ow h6 ttest ttest0cam \
    ellipg d81 supra-big hers-gp10 d81t h gap; do
    if ! timeout 300 "$ROOT/tools/solverdump/run.sh" "$case" "$VER" > "$OUT/$case/solver.txt.new"; then
        echo "solverdump failed: $case" >&2
        status=1
        continue
    fi
    mv "$OUT/$case/solver.txt.new" "$OUT/$case/solver.txt"
done
# T363: vanilla at other Mach numbers, from tests/data/machdumps.
for case in vanilla-m03 vanilla-m06 vanilla-m08; do
    mkdir -p "$OUT/$case"
    if ! timeout 300 "$ROOT/tools/solverdump/run.sh" "$ROOT/tests/data/machdumps/$case" "$VER" > "$OUT/$case/solver.txt.new"; then
        echo "solverdump failed: $case" >&2
        status=1
        continue
    fi
    mv "$OUT/$case/solver.txt.new" "$OUT/$case/solver.txt"
done
exit $status
