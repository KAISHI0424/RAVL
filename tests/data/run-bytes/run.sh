#!/usr/bin/env bash
# T233: run every scenario in this folder through the reference AVL 3.52 at
# start-up (`avl <name>.avl`, which reads <name>.run) and write ../run-bytes.txt.
# Needs tools/build_avl.sh first. Lines: '<name> title <i> <hex>' (RTITLE(i)
# as AVL prints it, trailing blanks dropped; 'unset' when AVL prints NULs),
# '<name> says <hex>' (an 'Ignoring unrecognized' line), '<name> read-error
# <line>' ('Internal run case defaults used' after a read error).
set -euo pipefail
cd "$(dirname "$0")"
AVL="$(cd ../../.. && pwd)/reference/build/avl"
out=../run-bytes.txt
echo "# T233: AVL 3.52 'avl <name>.avl' (reads <name>.run) then QUIT, in tests/data/run-bytes/ (run.sh). Titles and messages are hex of AVL's bytes." > "$out"
for f in r*.avl; do
    n=${f%.avl}
    printf 'QUIT\n' | GFORTRAN_UNBUFFERED_ALL=y timeout 30 "$AVL" "$f" > "/tmp/run-bytes-$n.log" 2>&1 || true
    python3 -I - "$n" "/tmp/run-bytes-$n.log" >> "$out" <<'PY'
import re, sys
name, log = sys.argv[1], open(sys.argv[2], 'rb').read().split(b'\n')
reading = False
for l in log:
    if l.startswith(b' Ignoring unrecognized'):
        print(name, 'says', l.hex())
    m = re.match(rb' Run case file .* read error on line +(\d+):', l)
    if m:
        print(name, 'read-error', int(m.group(1)))
    if l.startswith(b' Run cases read'):
        reading = True
        continue
    if reading:
        m = re.match(rb' +(\d+): (.*)$', l)
        if not m:
            reading = False
            continue
        t = m.group(2).rstrip(b' ')
        print(name, 'title', int(m.group(1)), 'unset' if t.strip(b'\0') == b'' else t.hex())
PY
done
