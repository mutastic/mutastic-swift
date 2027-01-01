# The build's verbs, one word each, the same as mutastic-rs's and the Java edition's where they
# have them: `just` lists them. A recipe is one line over cargo, swift or a script, so the words
# outlive the tools beneath. Each covers both halves: the Rust engine, and the Swift helper and
# samples.

set minimum-version := "1.59.0"
set default-list
# A recipe's arguments reach its commands as "$@", each as it was typed: a glob or a space in one
# isn't split or expanded again.
set positional-arguments

# The Swift packages: the SwiftSyntax helper, and the samples the tests run mutastic on.
helper := "helper"
samples := "samples/pricing"
# The Swift sources swift-format reads, named so that it never walks into a package's .build.
swift-sources := "helper/Package.swift helper/Sources helper/Tests samples/pricing/Package.swift samples/pricing/Sources samples/pricing/Tests samples/operators/Package.swift samples/operators/Sources samples/suggestions/Package.swift samples/suggestions/Sources samples/suggestions/Tests samples/checkout/Package.swift samples/checkout/Sources samples/checkout/Tests samples/courier/Package.swift samples/courier/Sources samples/courier/Tests samples/equivalence/Package.swift samples/equivalence/Sources samples/equivalence/Tests samples/fastpath/Package.swift samples/fastpath/Sources samples/fastpath/Tests samples/transfers/Package.swift samples/transfers/Sources samples/transfers/Tests samples/strict/Package.swift samples/strict/Sources samples/strict/Tests samples/isolated/Package.swift samples/isolated/Sources samples/isolated/Tests samples/allocations/Package.swift samples/allocations/Sources samples/allocations/Tests samples/values/Package.swift samples/values/Sources samples/values/Tests"

# Turns on the commit message hook
[group('setup')]
setup:
    git config core.hooksPath .githooks
    # git blame reads .git-blame-ignore-revs only when told to, and fails when
    # the file is named but missing; set it where the file exists.
    if [ -f .git-blame-ignore-revs ]; then git config blame.ignoreRevsFile .git-blame-ignore-revs; fi

# Says what this repository is, how to try it and where things are
[group('setup')]
start-here:
    @cat .github/start-here.txt

# Runs a mutastic command, run unless named (just run explain ID), on samples/pricing unless named
[group('run')]
run *args:
    sh scripts/run.sh "$@"

# Times the mutastic command, scenario by scenario, or those the arguments pick: just bench since,
# or just bench --slow 40
[group('run')]
bench *args:
    cargo build --locked --release --bin mutastic-swift
    swift build --package-path {{ helper }} --configuration release --product synsites --force-resolved-versions
    MUTASTIC_BIN=target/release/mutastic-swift MUTASTIC_SWIFT_SYNSITES="$PWD/{{ helper }}/.build/release/synsites" python3 -I scripts/bench.py "$@"

# Compiles the engine and the helper
[group('build')]
build:
    cargo build --locked
    swift build --package-path {{ helper }} --force-resolved-versions

# Installs the Swift edition built from here, with the site finder beside it, where mutastic looks
[group('build')]
install:
    sh scripts/package.sh --install

# Writes Cargo.lock and the packages' Package.resolved again, after changing a version
[group('build')]
lock:
    cargo update --workspace
    swift package --package-path {{ helper }} resolve
    swift package --package-path {{ samples }} resolve

# Formats the code
[group('check')]
fmt:
    cargo fmt --all
    swift format --in-place --recursive {{ swift-sources }}

# Checks the format and every lint, as errors, without the tests
[group('check')]
lint: && clippy
    cargo fmt --all --check
    swift format lint --strict --recursive {{ swift-sources }}
    swiftlint lint --strict --quiet

# Lints every Rust target, warnings as errors
[group('check')]
clippy:
    cargo clippy --all-targets --locked -- -D warnings

# Runs the tests: the engine's, the helper's and the samples'
[group('check')]
test:
    cargo test --locked
    swift test --package-path {{ helper }} --force-resolved-versions
    swift test --package-path {{ samples }} --force-resolved-versions

# Everything a pull request needs to pass: the format, the lints and the tests
[group('check')]
check: lint test

# What CI runs on a pull request: the checks
[group('check')]
ci: lint test

# Checks the dependencies' advisories, licences and sources with cargo-deny
[group('check')]
audit:
    cargo deny check

# Checks this edition against the editions' contract at its newest pin
[group('contract')]
contract:
    cargo test --locked --test contract

# Checks the README, CONTRIBUTING, the changelog and the files every edition has, against the
# contract's docs requirements at its newest pin
[group('contract')]
docs-check:
    sh scripts/docs-check.sh

# Pins the contract at a mutastic commit or branch, main by default, for this pull request
[group('contract')]
pin-contract SLUG *REF:
    sh scripts/pin-contract.sh "$@"

# Runs the helper's tests under a sanitizer: just sanitize address, or just sanitize thread.
# Each edition's `sanitize` names its own tools.
[group('unsafe')]
sanitize TOOL:
    case "$1" in \
      address | thread) swift test --package-path {{ helper }} --force-resolved-versions --sanitize="$1" ;; \
      *) echo "sanitize: '$1' isn't a sanitizer here; try: just sanitize address, or just sanitize thread" >&2; exit 2 ;; \
    esac

# Prints the next release's changelog section, as it would read
[group('merge')]
changelog-preview *args:
    sh scripts/changelog.sh preview "$@"

# Checks the changelog's entries, and that only a release edits CHANGELOG.md
[group('merge')]
changelog-check *args:
    sh scripts/changelog.sh check "$@"

# Merges a pull request once its checks pass, through the merge queue if main has one: just merge 7 body.txt
[group('merge')]
merge N *body:
    sh .githooks/merge-pr "$@"

# Runs a project of corpus/corpus.yaml as the nightly does, in CI; here, only a file:// fixture's
[group('ci')]
corpus *args:
    bash scripts/corpus-run.sh "$@"

# Checks the justfile's format, that its verbs are those .github/just-verbs.txt lists, and that
# `just start-here` names only verbs and paths that are here
[group('ci')]
[script('bash')]
justfile-check:
    set -euo pipefail
    just="{{ just_executable() }}"
    "$just" --justfile justfile --fmt --check
    if ! "$just" --justfile justfile --summary | tr ' ' '\n' | diff -u .github/just-verbs.txt -; then
      echo "The verbs aren't those .github/just-verbs.txt lists (-), but the justfile's (+)." >&2
      echo "People and agents type them: keep a verb, or say it's gone in the list and the docs." >&2
      exit 1
    fi
    sh scripts/start-here-check.sh "$just"
