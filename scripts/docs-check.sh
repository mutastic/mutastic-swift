#!/bin/sh
# Checks this repository's docs against the editions' contract's docs requirements: the files every
# edition has, the README's headings, links and output, CONTRIBUTING's headings and the latest
# release in the changelog. The check is the contract's shared tooling, docs/scripts/docs-check.mjs
# in mutastic, which every edition runs: this fetches it and the contract at the newest pin, the
# one crates/mutastic-swift/tests/contract.rs reads, and runs it here. It fails on a requirement
# that doesn't hold and that the Swift binding's docs block keeps no deviation for.
#
#   scripts/docs-check.sh
#
# It reads the latest release from the tags, so a clone needs them. It needs node, jq and curl.
set -eu
cd "$(dirname "$0")/.."
for tool in node jq curl; do
  command -v "$tool" > /dev/null || {
    echo "docs-check: $tool isn't on the PATH, and the contract's docs check needs it" >&2
    exit 1
  }
done
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
raw=$(jq -r .raw contract/source.json)
# The newest pin, by the shared tooling's own rule: the furthest along mutastic main.
curl --fail --silent --show-error --location --retry 5 "$raw/main/$(jq -r .tool contract/source.json)" \
  -o "$dir/contract.mjs"
commit=$(node "$dir/contract.mjs" newest)
curl --fail --silent --show-error --location --retry 5 "$raw/$commit/docs/scripts/docs-check.mjs" \
  -o "$dir/docs-check.mjs"
curl --fail --silent --show-error --location --retry 5 "$raw/$commit/$(jq -r .path contract/source.json)" \
  -o "$dir/contract.json"
echo "docs-check: the contract at $commit"
node "$dir/docs-check.mjs" swift --contract "$dir/contract.json" --repo .
