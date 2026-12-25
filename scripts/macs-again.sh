#!/bin/sh
# Runs a full run's Mac jobs again when GitHub had no Mac to give them. GitHub cancels a job no
# runner takes within about 15 minutes, so on a busy night the full run ends without having tested
# a Mac. Only those jobs are run again: a job that failed, or that a person cancelled, is left as
# it is, and so is the whole run, as it needs reading. The corpus run's Report is no such job: it
# sums the others up, so it fails while one is missing, and runs again with them. It needs gh, and
# GITHUB_REPOSITORY.
#
#   scripts/macs-again.sh [--dry-run] <run id>
set -eu
dry=
if [ "$1" = --dry-run ]; then
  dry=1
  shift
fi
run=$1
repo=repos/$GITHUB_REPOSITORY
# Each job that neither passed nor was skipped: its id, how it ended, and its name.
ended=$(gh api --paginate "$repo/actions/runs/$run/jobs?per_page=100" --jq '.jobs[]
  | select(.conclusion != "success" and .conclusion != "skipped")
  | [.id, .conclusion // .status, .name] | @tsv')
if [ -z "$ended" ]; then
  echo "Every job of run $run passed."
  exit 0
fi
tab=$(printf '\t')
untaken=0
while IFS=$tab read -r id how name; do
  [ "$name" != Report ] || continue
  if [ "$how" != cancelled ] || ! gh api "$repo/check-runs/$id/annotations" --jq '.[].message' |
    grep -q 'not acquired by Runner'; then
    echo "$name: $how, and not for want of a runner, so nothing is run again."
    exit 0
  fi
  echo "$name: no runner took it"
  untaken=$((untaken + 1))
done <<EOF
$ended
EOF
if [ "$untaken" -eq 0 ]; then
  echo "Only the Report failed, so nothing is run again."
  exit 0
fi
if [ -n "$dry" ]; then
  echo "A dry run: it would run those again."
  exit 0
fi
gh run rerun "$run" --failed --repo "$GITHUB_REPOSITORY"
