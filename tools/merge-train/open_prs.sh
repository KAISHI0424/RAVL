#!/bin/bash
# usage: open_prs.sh [REPO] > PRS.tsv
#
# Lists the open pull requests of REPO (default KAISHI0424/VOLAR) as
# tab-separated rows: number, base branch, head branch, updated time,
# draft flag; the input of stacks.py.  Pages with per_page=100&page=N.
set -eu
case "${1:-}" in -h|--help) sed -n '2,6s/^# \{0,1\}//p' "$0"; exit 0 ;; esac
repo=${1:-KAISHI0424/VOLAR}
page=1
while :; do
  rows=$(gh api "repos/$repo/pulls?state=open&per_page=100&page=$page" \
    --jq '.[] | [(.number|tostring), .base.ref, .head.ref, .updated_at, (.draft|tostring)] | @tsv')
  [ -n "$rows" ] || break
  printf '%s\n' "$rows"
  page=$((page + 1))
done
