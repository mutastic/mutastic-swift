#!/bin/sh
# `just run [command] [arguments]`: checks the toolchains, builds the site finder and the engine,
# then runs mutastic-swift. The command is mutastic's (`run`, `mutants`, `explain`, …), `run` unless
# the first word names one, so `just run`, `just run <dir>`, `just run --option` and `just run
# <command> [args]` all work; the package is samples/pricing unless an argument before `--` names
# one.
set -eu
top=$(cd "$(dirname "$0")/.." && pwd)

# MUTASTIC_BIN names a mutastic-swift to run as it is, as scripts/test-just.sh's stand-in does:
# nothing is checked or built for it.
if [ -z "${MUTASTIC_BIN:-}" ]; then
  # Whether version $1 is below $2, both as MAJOR.MINOR[.PATCH].
  below() {
    awk -v have="$1" -v need="$2" 'BEGIN {
      split(have, h, "."); split(need, n, ".")
      for (i = 1; i <= 3; i++) { if (h[i] + 0 < n[i] + 0) exit 0; if (h[i] + 0 > n[i] + 0) exit 1 }
      exit 1
    }'
  }

  # The toolchains, before anything is built, so a wrong one is named at once, not after the build.
  # rustup applies rust-toolchain.toml's pin in the checkout; a Rust from anywhere else doesn't.
  rustup_url="curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  pinned=$(sed -n 's/^channel = "\([0-9.]*\)"$/\1/p' "$top/rust-toolchain.toml")
  rustc=$(command -v rustc || true)
  if [ -z "$rustc" ]; then
    echo "mutastic: this checkout builds with Rust $pinned (rust-toolchain.toml), and there's no rustc on your PATH. Install rustup, which applies the pin:" >&2
    echo "  $rustup_url" >&2
    exit 2
  fi
  rust_have=$(cd "$top" && rustc --version | sed -n 's/^rustc \([0-9][0-9.]*\).*/\1/p')
  if [ -z "$rust_have" ] || below "$rust_have" "$pinned"; then
    echo "mutastic: this checkout builds with Rust $pinned (rust-toolchain.toml); the rustc on your PATH is ${rust_have:-unknown} ($rustc), which isn't rustup's, so the pin isn't applied. Install rustup, or put Rust $pinned first on your PATH:" >&2
    echo "  $rustup_url" >&2
    exit 2
  fi
  swift_needed=6.0
  swift=$(command -v swift || true)
  swift_have=
  if [ -n "$swift" ]; then
    swift_have=$(swift --version 2>&1 | sed -n 's/.*Swift version \([0-9][0-9.]*\).*/\1/p' | head -n 1)
  fi
  if [ -z "$swift_have" ] || below "$swift_have" "$swift_needed"; then
    echo "mutastic: this checkout builds with Swift $swift_needed or later (helper/Package.swift); the swift on your PATH is ${swift_have:-missing}${swift:+ ($swift)}. Install Swift 6 from swift.org, or Xcode 16 or later on macOS:" >&2
    echo "  https://www.swift.org/install/" >&2
    exit 2
  fi

  # The Swift image has clang and no cc, which Rust links with by default: link with clang there.
  if ! command -v cc > /dev/null 2>&1 && command -v clang > /dev/null 2>&1; then
    export CC=clang RUSTFLAGS="${RUSTFLAGS:-} -C linker=clang"
  fi
  swift build --package-path "$top/helper" --product synsites --force-resolved-versions
  cargo build --locked --manifest-path "$top/Cargo.toml"
fi

# The command, when the first word is one of mutastic's; `run` otherwise.
command=run
case ${1:-} in
  run | verify | explain | ignore | next | mutants | gate | baseline)
    command=$1
    shift
    ;;
esac
# Whether an argument before `--` is a package: a directory with a Package.swift. What follows `--`
# is the build's.
has_package=false
for argument in "$@"; do
  case $argument in
    --) break ;;
    -*) ;;
    *) if [ -f "$argument/Package.swift" ]; then has_package=true; fi ;;
  esac
done
# The sample is named as typed from the top, and last of mutastic's own words, before any `--`,
# where every command takes its directory, so the commands a card offers read as the docs' do.
if [ "$has_package" = false ]; then
  cd "$top"
  given=$#
  placed=false
  while [ "$given" -gt 0 ]; do
    argument=$1
    shift
    given=$((given - 1))
    if [ "$argument" = "--" ] && [ "$placed" = false ]; then
      set -- "$@" samples/pricing
      placed=true
    fi
    set -- "$@" "$argument"
  done
  if [ "$placed" = false ]; then
    set -- "$@" samples/pricing
  fi
fi
MUTASTIC_SWIFT_SYNSITES="${MUTASTIC_SWIFT_SYNSITES:-$top/helper/.build/debug/synsites}" \
  exec "${MUTASTIC_BIN:-$top/target/debug/mutastic-swift}" "$command" "$@"
