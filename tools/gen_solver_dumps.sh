#!/usr/bin/env bash
# Write the solver dump (tools/solverdump, T077) of the solver samples to
# reference/outputs/<case>/solver.txt: AVL 3.52's normalwash AIC matrix as
# SETUP assembles it and GUCALC's unit-solution circulations, 17 digits.
# The samples are ravl_testdata::SOLVER_CASES and VISCOUS_CASES.
#
# Usage: tools/gen_solver_dumps.sh [avl-version]    (default: 3.52)
# Needs gfortran (tools/build_avl.sh installs it). A sample whose dump fails
# is listed on stderr and makes the script exit 1.
set -euo pipefail

VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/reference/outputs"
status=0
# The viscous-drag samples (CDCL polars, T085) follow the solver samples.
for case in vanilla plane bd b737 testdes supra testcdcl-section testcdcl_surface; do
    if ! timeout 300 "$ROOT/tools/solverdump/run.sh" "$case" "$VER" > "$OUT/$case/solver.txt.new"; then
        echo "solverdump failed: $case" >&2
        status=1
        continue
    fi
    mv "$OUT/$case/solver.txt.new" "$OUT/$case/solver.txt"
done
exit $status
