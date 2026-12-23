#!/usr/bin/env bash
# Build and run the Fortran probes, writing their output to tests/data/probes/<name>.txt.
#
# Usage: tools/probes/run.sh [avl-version]      (default: 3.52)
#
# The outputs are committed: Rust tests compare VOLAR's ports with them. The
# reference CI job reruns this script and fails if any output changes.
set -euo pipefail

VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
"$ROOT/tools/probes/build.sh" "$VER"

DATA="$ROOT/tests/data/probes"
mkdir -p "$DATA"
for src in "$ROOT"/tools/probes/src/*.f90 "$ROOT"/tools/probes/src/*.f; do
    [ -e "$src" ] || continue
    name="$(basename "$src")"
    name="${name%.*}"
    # Probes run in the AVL sample folder, so they can open sample files by name.
    (cd "$ROOT/reference/avl-$VER/runs" && "$ROOT/reference/build/probes/$name") > "$DATA/$name.txt"
    echo "wrote tests/data/probes/$name.txt ($(wc -l < "$DATA/$name.txt") lines)"
done
