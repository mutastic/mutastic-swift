# Installing mutastic

To find out whether your Swift tests check what they run, you need one command, `mutastic`, the
same one the Java and Rust editions use. This page installs it, says how it runs the Swift edition
in a SwiftPM package or an Xcode project, and what that needs.

## Install it

On macOS or Linux:

```sh
curl -fsSL https://mutastic.io/install.sh | sh
```

That installs the latest release of `mutastic` for this machine into `~/.local/bin`, checked
against the release's `SHA256SUMS`. Run it again to update. The installer's own page,
[Installing mutastic](https://docs.mutastic.io/rust/install/), has what else it does and the
variables it reads.

There's no Windows build of the Swift edition: it runs on macOS and Linux. On Windows, run it in
WSL, with the line above. `install.ps1`, Windows' installer, is for Java and Rust projects.

## What you need

**Swift 6.0 or later**, the one your project builds with. On macOS that's Xcode 16 or later, with
`xcode-select` pointing at it; on Linux, a toolchain from
[swift.org](https://www.swift.org/install/). Nothing else: the Swift edition comes built, with
its site finder beside it.

## The first run

In a SwiftPM package or an Xcode project, `mutastic` fetches the Swift edition the first time it
runs there. Here that's `samples/pricing`, the small package [Getting started](getting-started.md)
runs it on:

```sh
mutastic run samples/pricing
```

It finds a `Package.swift`, an `.xcodeproj` or an `.xcworkspace` in the directory it's given, and
fetches the Swift edition's release for your machine from
[its releases](https://github.com/mutastic/mutastic-swift/releases): the newest of its own major
and minor version, `mutastic-swift-<version>-<os>-<arch>.tar.gz`. It checks the archive against the
release's `SHA256SUMS`, refuses one that doesn't match, and keeps it in
`~/.mutastic/swift-<version>/`. It says so, the first time only, then runs it. Here's that first
run in an empty home, as a script or an agent sees it, without a terminal:

```text
mutastic: this is a Swift project, so mutastic fetches its Swift edition, 1.5.1, into /Users/you/.mutastic: once
mutastic 1.5.1 · reading the Swift project…
building  11 mutants in one build · 4 workers
built     11 mutants in 6.9s · 1 round (build), none withdrawn
coverage  3 tests on swift 6.3.3 in 60ms · 11 mutants
 ❯ [pricing] Sources/Pricing/Pricing.swift (11 mutants | 1 missed) 158ms
   × discount() :12 >= becomes >
ran       11 mutants in 167ms · ✓ 10 caught · ✗ 1 missed · ○ 0 not covered · ⏱ 0 timed out
checked   1 missed mutant in 30ms · a test to write for 1
mutastic: PASS · score 90.9% (threshold 80) · 1 missed, 0 not covered, 10 caught of 11 mutants
reports: samples/pricing/.build/mutastic/mutation.json · samples/pricing/.build/mutastic/mutation.html
```

The missed mutant's card follows, as on every run: [Getting started](getting-started.md) reads it,
as a terminal shows it.
From then on it runs the one it kept, with nothing fetched. It hands the edition the command as it
was typed, so the output and the exit status are the Swift edition's.

Offline, with none kept, it stops and says so, and how to point it at a mirror
(`MUTASTIC_SWIFT_RELEASES`). `MUTASTIC_HOME` keeps releases somewhere other than `~/.mutastic`.

## Building it from source

For working on the Swift edition itself, or running a change before it's released. You need Swift
6.0 or later (on macOS, Xcode 16 or later), [rustup](https://rustup.rs), which installs the Rust
toolchain the repository pins the first time it's used, and [just](https://just.systems) 1.59.0 or
later. [CONTRIBUTING.md](https://github.com/mutastic/mutastic-swift/blob/main/CONTRIBUTING.md) has
the rest.

```sh
git clone https://github.com/mutastic/mutastic-swift.git
cd mutastic-swift
just install
```

`just install` builds two programs, each in release mode: `mutastic-swift`, the engine and the
command, and `synsites`, the site finder that reads your Swift with SwiftSyntax. It packs them as
`target/package/mutastic-swift-<version>-<os>-<arch>.tar.gz`, the shape a release's download has,
and puts what's in it in `~/.mutastic/swift-<version>/` (or under `MUTASTIC_HOME`, when that's
set), where `mutastic` runs it as it runs a release:

```text
~/.mutastic/swift-<version>/
  mutastic-swift
  synsites
  LICENSE  NOTICE  README.md
```

Check the build is the one there:

```sh
~/.mutastic/swift-<version>/mutastic-swift --version
```

<!-- output: install/version -->
```text
mutastic-swift 1.5.1
```

`mutastic-swift` looks for `synsites` beside itself, following a link to it. On Linux the site
finder is built with the Swift runtime inside it, so it runs whichever Swift your project uses.
`MUTASTIC_SWIFT_ENGINE` names a `mutastic-swift` for `mutastic` to run instead of the one it would
pick, such as one built in a checkout's `target/release`.

In a checkout, `just run` checks the toolchains, builds the site finder and the engine, and runs
them on `samples/pricing`, or on the package you name; `just run explain <id>` runs another
command. `MUTASTIC_SWIFT_SYNSITES` names a site finder that isn't beside the command, as a build
in the checkout's `target/debug` has none beside it.
