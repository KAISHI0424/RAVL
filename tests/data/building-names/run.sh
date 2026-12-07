#!/usr/bin/env bash
# T609: run every .avl file here through the reference AVL 3.52 (LOAD, then
# QUIT) and write ../building-names.txt: per file, AVL's "Building ..."
# lines (surfaces, bodies and their YDUPLICATE images) as hex bytes, the
# leading blank and trailing blanks removed, in the order AVL printed them.
# Needs tools/build_avl.sh first.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
AVL="$HERE/../../../reference/build/avl"
OUT="$HERE/../building-names.txt"
LOG=$(mktemp)
trap 'rm -f "$LOG"' EXIT
echo "# AVL 3.52 'LOAD <name>.avl' then QUIT, in building-names/ (T609): '<name> <n> <hex>' = AVL's n-th 'Building ...' line (surface, body, duplicate image), its leading blank and trailing blanks removed, as hex bytes; '<name> lines N' = how many." > "$OUT"
cd "$HERE"
for f in *.avl; do
    printf 'LOAD %s\nQUIT\n' "$f" | GFORTRAN_UNBUFFERED_ALL=y timeout 30 "$AVL" > "$LOG" 2>&1 || true
    python3 -I -c '
import sys
name, log = sys.argv[1], open(sys.argv[2], "rb").read()
lines = [l[1:].rstrip(b" ") for l in log.split(b"\n") if l.startswith(b"   Building ")]
for i, l in enumerate(lines, 1):
    print(name, i, l.hex())
print(name, "lines", len(lines))
' "${f%.avl}" "$LOG" >> "$OUT"
done
