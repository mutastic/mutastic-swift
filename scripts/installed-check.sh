#!/bin/sh
# Checks the edition as it's installed: `just install` into a home of its own, then mutastic-swift
# run from there, and through a link to it as a PATH directory would hold, lists samples/pricing's
# mutants with no MUTASTIC_SWIFT_SYNSITES, finding synsites beside it. The nightly runs it on macOS
# and Linux; it builds for release, so it takes minutes.
#
#   sh scripts/installed-check.sh
set -eu
top=$(cd "$(dirname "$0")/.." && pwd)
cd "$top"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

MUTASTIC_HOME="$work/home" just install
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
installed="$work/home/swift-$version"
for file in mutastic-swift synsites LICENSE NOTICE README.md; do
  [ -f "$installed/$file" ] || {
    echo "installed-check: $installed has no $file" >&2
    exit 1
  }
done
mkdir "$work/bin"
ln -s "$installed/mutastic-swift" "$work/bin/mutastic-swift"
for command in "$installed/mutastic-swift" "$work/bin/mutastic-swift"; do
  listed=$(cd samples/pricing && env -u MUTASTIC_SWIFT_SYNSITES "$command" mutants | wc -l)
  [ "$listed" -gt 0 ] || {
    echo "installed-check: $command listed no mutants in samples/pricing" >&2
    exit 1
  }
  echo "installed-check: $command lists $listed lines of mutants"
done
"$installed/mutastic-swift" --version
