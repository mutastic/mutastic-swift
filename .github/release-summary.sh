#!/usr/bin/env bash
# What the approver of a release reads before approving it: the draft release TAG as it is on
# GitHub, written by this script, not by a person or an agent. The version and a link to the draft;
# each asset with its size and the digest GitHub took as it was uploaded; each archive's digest held
# to the SHA256SUMS on the draft, which the front door checks what it fetches against; and the
# notes, the release's section of CHANGELOG.md. release.yml writes it as the draft job's summary,
# where it waits beside the publish job's *Review deployments*, as mutastic-rs's does.
#
#   GH_TOKEN=... .github/release-summary.sh vX.Y.Z [owner/repo]
#
# It fails when an archive's digest isn't the one SHA256SUMS lists, or the draft has no
# SHA256SUMS, after writing the rest, so the approver sees what's wrong.
set -u

tag=${1:?"usage: release-summary.sh vX.Y.Z [owner/repo]"}
repo=${2:-${GITHUB_REPOSITORY:?"name the repository: release-summary.sh $tag owner/repo"}}
summary=${GITHUB_STEP_SUMMARY:-/dev/stdout}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
failed=0

say() { printf '%s\n' "$@" >> "$summary"; }

release=$(gh release view "$tag" --repo "$repo" --json isDraft,url,body,assets) ||
  { echo "::error::there's no release $tag in $repo"; exit 1; }
if [ "$(jq -r .isDraft <<< "$release")" != true ]; then
  echo "::error::$tag is already published"
  exit 1
fi

say "## mutastic-swift ${tag#v}, a draft to publish" ""
say "- **The draft:** $(jq -r .url <<< "$release")"
say "- **Publishing it:** approve the publish job's deployment to \`release\` (*Review deployments*). The job checks the draft again, then publishes it as the latest release and starts \`release-verify.yml\`." ""

say "### Assets" "" "| Asset | Size | SHA-256, as GitHub received it |" "| --- | ---: | --- |"
jq -r '.assets[] | "| `\(.name)` | \(.size) | `\(.digest // "none" | ltrimstr("sha256:"))` |"' <<< "$release" >> "$summary"
say ""

say "### Each archive, against SHA256SUMS" ""
if gh release download "$tag" --repo "$repo" --dir "$dir" --pattern SHA256SUMS > /dev/null; then
  while read -r name digest; do
    listed=$(awk -v name="$name" '$2 == name || $2 == "*" name { print $1 }' "$dir/SHA256SUMS")
    if [ -n "$listed" ] && [ "$digest" = "sha256:$listed" ]; then
      say "- ✓ \`$name\`"
    else
      say "- ✗ \`$name\` is ${digest:-without a digest} on GitHub, but SHA256SUMS lists ${listed:-nothing}"
      echo "::error::$name doesn't match SHA256SUMS"
      failed=1
    fi
  done < <(jq -r '.assets[] | select(.name | endswith(".tar.gz")) | "\(.name) \(.digest // "")"' <<< "$release")
else
  say "- ✗ the draft has no SHA256SUMS to check against"
  echo "::error::$tag has no SHA256SUMS"
  failed=1
fi
say ""

say "### The notes, from CHANGELOG.md" ""
jq -r .body <<< "$release" >> "$summary"

exit "$failed"
