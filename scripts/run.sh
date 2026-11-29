#!/bin/sh
# `just run [package directory] [--threshold=N]`: builds the site finder and the engine, then runs
# mutastic-swift on the package, samples/pricing unless one is named.
set -eu
top=$(cd "$(dirname "$0")/.." && pwd)
# The Swift image has clang and no cc, which Rust links with by default: link with clang there.
if ! command -v cc > /dev/null 2>&1 && command -v clang > /dev/null 2>&1; then
  export CC=clang RUSTFLAGS="${RUSTFLAGS:-} -C linker=clang"
fi
swift build --package-path "$top/helper" --product synsites --force-resolved-versions
cargo build --locked --manifest-path "$top/Cargo.toml"
has_package=false
for argument in "$@"; do
  case $argument in
    --*) ;;
    *) has_package=true ;;
  esac
done
# The sample is named as typed from the top, so the commands a card offers read as the docs' do.
if [ "$has_package" = false ]; then
  cd "$top"
  set -- samples/pricing "$@"
fi
MUTASTIC_SWIFT_SYNSITES="$top/helper/.build/debug/synsites" exec "$top/target/debug/mutastic-swift" run "$@"
