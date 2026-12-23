#!/usr/bin/env bash
# T091: AVL's own run time for b737's run case 1 (load, OPER, X), to set
# next to VOLAR's `solve_chain_b737/chain` benchmark
# (`cargo bench -p volar-aero --bench kernels -- solve_chain_b737/chain`).
# Needs the reference build (tools/build_avl.sh). Prints the wall time of
# each of N runs (default 3) of `X` and of the same session without `X`
# (start-up and loading), in seconds.
#
# Measured 2026-12-11 (4 cores, AVL built -O2 -fdefault-real-8, VOLAR
# release): AVL's X 5.4-5.6 s (loading alone 0.05 s); VOLAR's whole chain
# 0.47 s parallel, 0.70 s serial; a prepared state 21 ms, a fast state
# 1 ms (`vortex_forces_b737`, T837/T984).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
avl="$root/reference/build/avl"
runs="$root/reference/avl-3.52/runs"
n="${1:-3}"
[ -x "$avl" ] || { echo "no AVL build at $avl (run tools/build_avl.sh)" >&2; exit 1; }
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
printf 'oper\nx\n\nquit\n' > "$tmp/x.keys"
printf 'oper\n\nquit\n' > "$tmp/load.keys"
cd "$runs"
for what in x load; do
  for _ in $(seq "$n"); do
    s=$(date +%s.%N)
    timeout 120 xvfb-run -a "$avl" b737 < "$tmp/$what.keys" > "$tmp/$what.log" 2>&1
    e=$(date +%s.%N)
    echo "$what $(echo "$e - $s" | bc)"
  done
done
grep -q "CLtot" "$tmp/x.log" || { echo "X printed no totals" >&2; exit 1; }
