#!/bin/sh
# Builds the Swift edition as it's released and installed: mutastic-swift and the site finder,
# synsites, side by side in one directory, where mutastic-swift looks for synsites first, so no
# MUTASTIC_SWIFT_SYNSITES is needed. `just install` runs it with --install.
#
#   scripts/package.sh [--install] [--target <target>]
#
# Writes target/package/mutastic-swift-<version>-<os>-<arch>.tar.gz (os macos or linux, arch arm64
# or x86_64), holding mutastic-swift-<version>-<os>-<arch>/ with mutastic-swift, synsites,
# LICENSE, NOTICE and README.md, as mutastic-rs's release holds mutastic and cargo-mutastic. The version is Cargo.toml's, the
# target Rust's name for this machine, or the one given: on a Mac, either Mac target, as the
# release builds Intel macOS on an Apple silicon runner (.github/workflows/release.yml). With
# --install, it also puts that directory's contents in
# ${MUTASTIC_HOME:-~/.mutastic}/swift-<version>/, where the front door finds the Swift edition, as
# it finds the Java edition's releases in mutastic-<version>/.
set -eu
cd "$(dirname "$0")/.."

usage() {
  sed -n '6s/^# */usage: /p' "$0" >&2
  exit 2
}
install=false
host=$(rustc -vV | sed -n 's/^host: //p')
target=$host
while [ $# -gt 0 ]; do
  case $1 in
    --install) install=true ;;
    --target)
      [ $# -gt 1 ] || usage
      target=$2
      shift
      ;;
    *) usage ;;
  esac
  shift
done

# Another target is built only on a Mac, for the other Mac: Cargo is told the target, so the
# binary lands in target/<target>/release, and SwiftPM the architecture.
cargo_target=
built=target/release
swift_arch=
if [ "$target" != "$host" ]; then
  case $host:$target in
    *-apple-darwin:aarch64-apple-darwin) swift_arch="--arch arm64" ;;
    *-apple-darwin:x86_64-apple-darwin) swift_arch="--arch x86_64" ;;
    *)
      echo "package: $host can't build for $target; build it on a machine of its own" >&2
      exit 2
      ;;
  esac
  cargo_target="--target $target"
  built=target/$target/release
fi

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
# The archive is named for the target's os and architecture, as mutastic-rs's are.
case $target in
  aarch64-apple-darwin) system=macos-arm64 ;;
  x86_64-apple-darwin) system=macos-x86_64 ;;
  x86_64-unknown-linux-gnu) system=linux-x86_64 ;;
  aarch64-unknown-linux-gnu) system=linux-arm64 ;;
  *)
    echo "package: there's no release name for $target: add its os and architecture here" >&2
    exit 2
    ;;
esac
name="mutastic-swift-$version-$system"

echo "package: mutastic-swift $version for $target"
# shellcheck disable=SC2086 # $cargo_target is one option and its value, or none
cargo build --release --locked -p mutastic-swift $cargo_target
# On Linux the Swift runtime goes in the site finder, so it runs whichever Swift the project uses.
static=
if [ "$(uname -s)" = Linux ]; then
  static=--static-swift-stdlib
fi
# shellcheck disable=SC2086 # $static and $swift_arch are each an option or none
swift build -c release --package-path helper --product synsites --force-resolved-versions $static $swift_arch
# shellcheck disable=SC2086 # as above
helper_bin=$(swift build -c release --package-path helper --show-bin-path $swift_arch)

out=target/package
rm -rf "${out:?}/$name" "$out/$name.tar.gz"
mkdir -p "$out/$name"
cp "$built/mutastic-swift" "$helper_bin/synsites" LICENSE NOTICE README.md "$out/$name/"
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
