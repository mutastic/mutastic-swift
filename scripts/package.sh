#!/bin/sh
# Builds the Swift edition as it's released and installed: mutastic-swift and the site finder,
# synsites, side by side in one directory, where mutastic-swift looks for synsites first, so no
# MUTASTIC_SWIFT_SYNSITES is needed. `just install` runs it with --install.
#
#   scripts/package.sh [--install]
#
# Writes target/package/mutastic-swift-<version>-<target>.tar.gz, holding
# mutastic-swift-<version>-<target>/ with mutastic-swift, synsites, LICENSE, NOTICE and README.md,
# as mutastic-rs's release holds mutastic and cargo-mutastic. The version is Cargo.toml's, the
# target Rust's name for this machine. With --install, it also puts that directory's contents in
# ${MUTASTIC_HOME:-~/.mutastic}/swift-<version>/, where the front door finds the Swift edition, as
# it finds the Java edition's releases in mutastic-<version>/.
set -eu
cd "$(dirname "$0")/.."

install=false
case "${1:-}" in
  --install) install=true ;;
  "") ;;
  *)
    sed -n '6s/^# */usage: /p' "$0" >&2
    exit 2
    ;;
esac

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
target=$(rustc -vV | sed -n 's/^host: //p')
name="mutastic-swift-$version-$target"

echo "package: mutastic-swift $version for $target"
cargo build --release --locked -p mutastic-swift
# On Linux the Swift runtime goes in the site finder, so it runs whichever Swift the project uses.
static=
if [ "$(uname -s)" = Linux ]; then
  static=--static-swift-stdlib
fi
# shellcheck disable=SC2086 # $static is one option or none
swift build -c release --package-path helper --product synsites --force-resolved-versions $static
helper_bin=$(swift build -c release --package-path helper --show-bin-path)

out=target/package
rm -rf "${out:?}/$name" "$out/$name.tar.gz"
mkdir -p "$out/$name"
cp target/release/mutastic-swift "$helper_bin/synsites" LICENSE NOTICE README.md "$out/$name/"
tar -czf "$out/$name.tar.gz" -C "$out" "$name"
echo "package: $out/$name.tar.gz"

if [ "$install" = true ]; then
  home=${MUTASTIC_HOME:-$HOME/.mutastic}
  into="$home/swift-$version"
  rm -rf "$into"
  mkdir -p "$into"
  cp "$out/$name/"* "$into/"
  echo "package: installed $version in $into, where mutastic looks for the Swift edition"
fi
