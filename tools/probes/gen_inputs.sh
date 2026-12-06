#!/usr/bin/env bash
# Regenerate every probe input file in tools/probes/data/ from its script:
# tools/probes/data/gen_<name>.py writes tools/probes/data/<name>.txt.
#
# Usage: tools/probes/gen_inputs.sh
#
# The inputs are committed; the reference CI job reruns this script and fails
# if any of them changes (T153), so an input can only change with its script.
set -euo pipefail

DATA="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/data"
for gen in "$DATA"/gen_*.py; do
    [ -e "$gen" ] || continue
    name="$(basename "$gen" .py)"
    out="$DATA/${name#gen_}.txt"
    python3 -I "$gen" > "$out"
    echo "wrote tools/probes/data/$(basename "$out") ($(wc -l < "$out") lines)"
done
