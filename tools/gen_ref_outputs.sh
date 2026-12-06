#!/usr/bin/env bash
# Regenerate reference outputs for every sample .avl file.
#
# Usage: tools/gen_ref_outputs.sh [avl-version]     (default: 3.52)
#
# Runs tools/run_avl_ref.sh on each reference/avl-<version>/runs/*.avl, writing to
# reference/outputs/<case>/, and records the result of each case in
# reference/outputs/STATUS.txt ("ok" or "fail: <reason>").
# Always exits 0 when the sweep itself completed: AVL failing on a sample is data,
# recorded in STATUS.txt, not an error of this script.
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
