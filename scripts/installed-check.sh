#!/bin/sh
# Checks the edition as it's installed: `just install` into a home of its own, or a release archive
# unpacked there as the front door's first-use fetch unpacks it, then mutastic-swift run from there,
# and through a link to it as a PATH directory would hold, lists samples/pricing's mutants with no
# MUTASTIC_SWIFT_SYNSITES, finding synsites beside it. The nightly runs it on macOS and Linux, and
# the release on each archive it publishes; built here, it builds for release, so it takes minutes.
#
#   sh scripts/installed-check.sh [mutastic-swift-<version>-<os>-<arch>.tar.gz]
set -eu
archive=
case $# in
  0) ;;
  1) archive=$(cd "$(dirname "$1")" && pwd)/$(basename "$1") ;;
  *)
    sed -n '8s/^# */usage: /p' "$0" >&2
    exit 2
    ;;
esac
top=$(cd "$(dirname "$0")/.." && pwd)
cd "$top"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
installed="$work/home/swift-$version"
if [ -n "$archive" ]; then
  # The archive holds one directory, mutastic-swift-<version>-<os>-<arch>/, and nothing beside it.
  name=$(basename "$archive" .tar.gz)
  case $name in
    "mutastic-swift-$version-"macos-arm64 | "mutastic-swift-$version-"macos-x86_64 | \
      "mutastic-swift-$version-"linux-arm64 | "mutastic-swift-$version-"linux-x86_64) ;;
    *)
      echo "installed-check: $archive isn't named mutastic-swift-$version-<os>-<arch>.tar.gz" >&2
      exit 1
      ;;
  esac
  tops=$(tar -tzf "$archive" | sed 's|/.*||' | sort -u)
  [ "$tops" = "$name" ] || {
    echo "installed-check: $archive should hold only $name/, but holds: $tops" >&2
    exit 1
  }
  mkdir -p "$work/unpacked" "$installed"
  tar -xzf "$archive" -C "$work/unpacked"
  cp "$work/unpacked/$name/"* "$installed/"
else
  MUTASTIC_HOME="$work/home" just install
fi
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
