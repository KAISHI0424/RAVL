#!/bin/bash
# usage: ci_state.sh [TRAIN.tsv]
#
# Prints, for each row (number, base, head) of TRAIN.tsv (default
# /tmp/train.tsv), the pull request's state, merged flag, mergeable state,
# head commit and the conclusion of its GitHub Actions test jobs.
# REPO (default KAISHI0424/VOLAR) names the repository.
set -eu
case "${1:-}" in -h|--help) sed -n '2,8s/^# \{0,1\}//p' "$0"; exit 0 ;; esac
repo=${REPO:-KAISHI0424/VOLAR}
while IFS=$'\t' read -r pr _base _head _rest; do
  case "$pr" in ''|'#'*) continue ;; esac
  j=$(gh api "repos/$repo/pulls/$pr" --jq '[.state, (.merged|tostring), .head.sha, .mergeable_state] | @tsv')
  sha=$(printf '%s' "$j" | cut -f3)
  runs=$(gh api "repos/$repo/commits/$sha/check-runs?per_page=100" \
    --jq '[.check_runs[] | select(.app.slug=="github-actions") | .name + ":" + (.conclusion // .status)] | sort | join(" ")')
  printf '%s\t%s\t%s\t%s\n' "$pr" "$(printf '%s' "$j" | cut -f1,2,4)" "${sha:0:7}" "$runs"
done < "${1:-/tmp/train.tsv}"
