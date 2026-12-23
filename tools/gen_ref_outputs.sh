#!/usr/bin/env bash
# Regenerate reference outputs for every sample .avl file.
#
# Usage: tools/gen_ref_outputs.sh [avl-version]     (default: 3.52)
#
# Runs tools/run_avl_ref.sh on each reference/avl-<version>/runs/*.avl, writing to
# reference/outputs/<case>/, and records the result of each case in
# reference/outputs/STATUS.txt ("ok" or "fail: <reason>").
# AVL failing on a sample of the sweep is data, recorded in STATUS.txt, not an error
# of this script. Then tools/run_avl_commands.sh saves the other OPER output commands
# for the solver samples (and a second, sideslipped state of vanilla and bd);
# a failure there makes the script exit 1.
set -euo pipefail

VER="${1:-3.52}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTROOT="$ROOT/reference/outputs"
mkdir -p "$OUTROOT"
STATUS="$OUTROOT/STATUS.txt"
{
    echo "# Reference AVL $VER sweep over runs/*.avl (written by tools/gen_ref_outputs.sh)"
    echo "# case: ok | fail: <reason>"
} > "$STATUS"

for f in "$ROOT/reference/avl-$VER/runs/"*.avl; do
    c="$(basename "$f" .avl)"
    if msg="$("$ROOT/tools/run_avl_ref.sh" "$c" "$OUTROOT/$c" "$VER" 2>&1)"; then
        echo "$c: ok" >> "$STATUS"
    else
        reason="$(echo "$msg" | grep -E '^(missing|AVL exited)' | sed "s|$ROOT/||g" | tr '\n' ';' | sed 's/;$//; s/;/; /g')"
        echo "$c: fail: $reason" >> "$STATUS"
    fi
done
grep -c ': ok$' "$STATUS" | xargs echo "ok:"
grep ': fail' "$STATUS" || true

# The other OPER output commands of the first run case (T360), for the solver
# samples (volar_testdata::SOLVER_CASES): a second AVL session per sample, written
# to <case>/text and <case>/mrf, so the files above stay as they are. These six
# all run, so a failure here is an error of the tooling.
status=0
for c in vanilla plane bd b737 testdes supra; do
    if ! "$ROOT/tools/run_avl_commands.sh" "$c" "$OUTROOT/$c" "$VER" > /dev/null; then
        echo "command outputs failed: $c" >&2
        status=1
    fi
done
# A second state (T390): vanilla and bd sideslipped, rolling and yawing with
# the rudder deflected, so the entries that vanish in symmetric flight are
# checked; files end in -s.
for c in vanilla bd; do
    if ! "$ROOT/tools/run_avl_commands.sh" "$c" "$OUTROOT/$c" "$VER" s > /dev/null; then
        echo "command outputs (state s) failed: $c" >&2
        status=1
    fi
done
exit $status
