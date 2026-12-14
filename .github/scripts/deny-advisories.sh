#!/usr/bin/env bash
# T814 (Kaishi's choice on T384): security advisories and yanked crates
# warn on pull requests and block on pushes to main and on the weekly
# scheduled run (.github/workflows/deny-weekly.yml). Licences and bans are
# checked separately and block everywhere.
#
# Usage: deny-advisories.sh warn|block [cargo-deny options before "check"]
#   warn:  print the findings and a GitHub warning annotation, exit 0
#   block: print the findings, exit 1
set -uo pipefail
mode="${1:-}"
case "$mode" in
    warn|block) shift ;;
    *) echo "usage: deny-advisories.sh warn|block [cargo-deny options]" >&2; exit 2 ;;
esac
log=$(mktemp)
trap 'rm -f "$log"' EXIT
if cargo deny "$@" check advisories > "$log" 2>&1; then
    cat "$log"
    echo "ok: no advisories or yanked crates"
    exit 0
fi
cat "$log"
if [ "$mode" = warn ]; then
    echo "::warning title=cargo deny advisories::cargo deny found an advisory or a yanked crate (see this step's log). Pull requests only warn; the push to main and the weekly run fail on it."
    exit 0
fi
echo "error: cargo deny found an advisory or a yanked crate" >&2
exit 1
