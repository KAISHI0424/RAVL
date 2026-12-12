#!/bin/bash
# usage: selftest.sh
#
# Dry-run test of the merge-train scripts: every script answers --help,
# stacks.py groups fixtures/prs.tsv as fixtures/stacks.expected says, and
# cascade.sh chains two branches of a scratch repository whose TASKS.md
# edits conflict (no network, no push, no cargo).
set -eu
case "${1:-}" in -h|--help) sed -n '2,7s/^# \{0,1\}//p' "$0"; exit 0 ;; esac
here=$(cd "$(dirname "$0")" && pwd)
fail() { echo "selftest: $*" >&2; exit 1; }
for s in cascade.sh ci_state.sh open_prs.sh selftest.sh stacks.py resolve_tasks.py resolve_union.py; do
  out=$("$here/$s" --help) || fail "$s --help exited $?"
  case "$out" in *usage:*) ;; *) fail "$s --help has no usage line" ;; esac
done
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
python3 "$here/stacks.py" "$here/fixtures/prs.tsv" > "$tmp/out" 2> "$tmp/err"
diff -u "$here/fixtures/stacks.expected" "$tmp/out" || fail "stacks.py output"
diff -u "$here/fixtures/stacks.stderr" "$tmp/err" || fail "stacks.py warnings"

# Scratch repository: main has T1, T2 todo; x1 marks T1 done and adds
# T3; y1 marks T2 done and adds T4 at the same place (a conflict).
repo=$tmp/repo
git init -q -b main "$repo"
cd "$repo"
git config user.name selftest
git config user.email selftest@invalid
row() { printf '| %s | [auto] | S | task %s | - | check | %s |\n' "$1" "$1" "$2"; }
{ echo '# Tasks'; row T1 todo; row T2 todo; echo 'end'; } > TASKS.md
git add TASKS.md && git commit -q -m base
git checkout -q -b x1
{ echo '# Tasks'; row T1 'done x1'; row T2 todo; row T3 todo; echo 'end'; } > TASKS.md
echo x > x.txt
git add -A && git commit -q -m x1
git checkout -q -b y1 main
{ echo '# Tasks'; row T1 todo; row T2 'done y1'; row T4 todo; echo 'end'; } > TASKS.md
echo y > y.txt
git add -A && git commit -q -m y1
printf '1\tmain\tx1\n2\tmain\ty1\n' > "$tmp/train.tsv"
NOFETCH=1 NOREADME=1 NOPUSH=1 LOCAL=1 "$here/cascade.sh" "$tmp/train.tsv" main > "$tmp/cascade.out" \
  || fail "cascade.sh exited $?: $(cat "$tmp/cascade.out")"
[ "$(wc -l < "$tmp/cascade.out")" -eq 2 ] || fail "cascade.sh rows: $(cat "$tmp/cascade.out")"
git checkout -q y1
git merge-base --is-ancestor x1 y1 || fail "y1 does not hold x1"
[ -f x.txt ] && [ -f y.txt ] || fail "y1 lacks x1's or its own file"
want=$({ echo '# Tasks'; row T1 'done x1'; row T2 'done y1'; row T4 todo; row T3 todo; echo 'end'; })
[ "$(cat TASKS.md)" = "$want" ] || fail "TASKS.md after the cascade:
$(cat TASKS.md)"
# A conflict outside TASKS.md stops the cascade with exit 2.
git checkout -q -b z1 main
echo z > x.txt && git add x.txt && git commit -q -m z1
printf '3\tmain\tz1\n' > "$tmp/train2.tsv"
set +e
NOFETCH=1 NOREADME=1 NOPUSH=1 LOCAL=1 "$here/cascade.sh" "$tmp/train2.tsv" y1 > "$tmp/c2.out"
code=$?
set -e
[ "$code" -eq 2 ] || fail "a real conflict should exit 2, got $code: $(cat "$tmp/c2.out")"
grep -q '^CONFLICT at 3 z1: x.txt$' "$tmp/c2.out" || fail "conflict message: $(cat "$tmp/c2.out")"
git merge --abort
echo "merge-train selftest: OK"
