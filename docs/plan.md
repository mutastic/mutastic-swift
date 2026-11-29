# The Swift edition's plan

What the Swift edition's first release has to do, and the order it's built in. Written 26 Nov
2026, from a spike (13 Nov) and a survey of public Swift projects (26 Nov).

## Why

The Java edition's first runs on real projects failed in a dozen ways that were found only after
releasing, and each one was someone's first impression. The Swift edition starts where Java ended
up: surveyed on real projects before it's built, gated on a pinned corpus before it ships, and
covering the projects Swift developers actually have, which are mostly Xcode apps with XCTest, not
only SwiftPM packages with Swift Testing.

No Swift tool today has cards, `--since`, ignores, a gate or agent support, and on Swift 6.3 the
alternatives can report a score of 0% without saying why.

## Settled

- **Scope:** SwiftPM packages **and** Xcode projects in the first release.
- **Platforms:** macOS and Linux. Windows gets a clear refusal naming what's missing.
- **Oldest toolchain:** Swift 6.0 and Xcode 16. Older is refused by name.
- **Repository:** this one, depending on library crates of the Rust edition's by git tag; nothing is
  published to crates.io.
- **Parser:** SwiftSyntax, shipped as a prebuilt helper, never tree-sitter-swift. In the spike,
  tree-sitter-swift ignored precedence and wrote a wrong mutant that compiled.
- **Switch shape:** "hoist", one mutant per arm, each arm a whole statement or initializer. The
  branches of an `if` are type-checked separately, so no expression holds two mutants, and the
  spike's builds had no "expression too complex" errors with it.
- **Version:** the first release is numbered as the release train it ships on, so all three
  editions share version numbers. The train doesn't wait: if Swift isn't ready, a release leaves
  with Java and Rust, and Swift ships when its gate is green.

## What "complete" means

The first release is done when all of these hold:

1. **Every command the Rust edition has:** `run`, `mutants`, `next`, `explain`, `verify`, `ignore`
   with `--propose`/`--accept`, `gate`, baseline, `--since`, shards, build arguments after `--`,
   `mutastic.yaml`.
2. **Every output:** human, agent, `jsonl` events, `mutation.json` and the HTML report, GitHub
   annotations. The editions' contract has a Swift column with no pending entries; every
   difference is registered with its reason.
3. **Both test libraries:** Swift Testing and XCTest, alone or mixed in one target.
4. **Both build systems:** SwiftPM, and Xcode projects and workspaces (macOS and iOS-simulator
   destinations).
5. **Both platforms:** macOS and Linux in CI, and the release built for both architectures of
   each.
6. **The corpus:** about 25 pinned public projects run nightly, each `score`, `refused` (with the
   right code) or `known:<bug>`; the release candidate runs them all.
7. **Docs:** Swift tabs on every shared page, a Swift quick start, install, and a differences
   page. The agent plugin's skill knows Swift.
8. **Installed by the same command:** the front door finds `Package.swift`, `.xcodeproj` or
   `.xcworkspace` and fetches the Swift edition the first time, as it does for Java.
9. **Installed whole:** the site finder, `synsites`, beside `mutastic-swift`, where it looks
   first, and the banner and `--version` showing the train's version, not the crate's `0.0.0`.
10. **Order-dependent catches guarded (core):** a catch counts only if the tests a mutant ran
    pass, in the same order, with no mutant live; otherwise the mutant is judged on the whole
    suite, and the test is named order-dependent, its other catches standing. swift-log's
    `traceAndAbove()` fails after its `GlobalLoggerTest` tests when coverage runs a few together,
    and was a false catch of an equivalent mutant (29 Nov).
11. **One run a package (core):** a lock in `.build/mutastic`, as the Java edition's
    `build/mutastic/lock`, and a clear "another mutastic run is using <dir>" when it's held: two
    runs on one package rewrite each other's files.

## Lessons applied

| Lesson | What the Swift edition does from day one |
|---|---|
| First-run failures were found after release | A corpus survey before the engine is finished; a pinned corpus nightly from the first merge; the release gated on it |
| A toolchain problem was blamed on the wrong thing | Refusals in the errors standard for: no Swift toolchain or too old, no Xcode or the wrong `xcode-select`, no scheme or several, a destination that isn't installed, signing required, a package that won't resolve offline, Apple-only modules on Linux |
| Test helpers loaded wrongly caused false red baselines | `@testable import` needs a debug build with testability: checked. A crash ends the whole test process, so one test at a time is run again to name the test that caught it |
| Logging calls dominate survivors | Arid from day one: `os.Logger`, `os_log`, `print`, `debugPrint`, `NSLog`, `assert`/`precondition` messages, and a project's wrappers whose body only logs |
| Generated code floods the mutant list | `.pb.swift`, SwiftGen and Sourcery output, `// Generated` headers and macro expansions are skipped, out of `mutants` and the totals |
| Mutants that don't compile cost rounds | The settle loop withdraws unviable mutants with the compiler's reason, and `+` to `-` on chains that aren't numbers is skipped up front |
| Flaky tests caught mutants falsely | Flaky detection, and likely-flaky catches dropped, as both editions do |
| Bad bytes and AppleDouble files crashed the spike | `._*` files are skipped; non-UTF-8 source never panics |
| A red nightly went unnoticed for days | A self-run with floors from the first release, and a red nightly opens or comments on an issue |
| Releases took many hand steps | Built on the current release shape from the start: staged on tag, one approval |
| Scratch folders grew to gigabytes | Builds and DerivedData go under one `target/mutastic` folder per project, cleaned by size |
| Cards that weren't true did harm | Every operator's card is checked by running the mutant, across Swift's shapes: optionals, `guard`, `if let`, `switch`, `try?` and result builders |

## The work, in order

Each slice ends with something merged and green. Slices 2 to 4 can run side by side once 1 is in.

0. **Survey first.** About 25 public projects across the shapes: SwiftPM libraries, server-side
   packages that build on Linux, a macro package, Xcode apps, XCTest-only, Swift Testing-only and
   mixed, Swift 5 and 6 language modes. Each failure becomes a card. Output:
   [`corpus/corpus.yaml`](../corpus/corpus.yaml), with an `expect:` per project. *Done.*
1. **Foundations.** The Rust edition carved into library crates this edition depends on (config,
   ids, records, baseline, ignores, cards and reports, gate, `next`/`explain`/`verify`, beside the
   output kit). The contract reshaped for N editions, with Swift's binding block written first. CI
   shaped for Linux first. The front door dispatches to the Swift edition. This repository
   scaffolded: verbs, hooks, merge, lint and CI.
2. **The engine.** The SwiftSyntax helper, prebuilt for macOS arm64/x86_64 and Linux
   x86_64/aarch64, pinned by checksum. Operators matching the Rust set where Swift has the shape,
   plus Swift's own: a `??` default removed, a `guard` removed, `try?` to `nil`, optional chaining,
   `if let` inverted. The hoist switch, the settle loop, equivalence skips, arid and generated-code
   skips. `#if` branches that aren't compiled get no mutants.
3. **Running tests.** SwiftPM: one build with every mutant; the test binary run directly; Swift
   Testing's event stream and XCTest's output both read. Coverage for not-covered mutants and test
   selection. Crash blame by running one test at a time; timeouts; workers; flaky and likely-flaky.
4. **Xcode.** `xcodebuild build-for-testing` once, then `test-without-building` from the
   `.xctestrun`, with `-only-testing` per test. The scheme and destination chosen, or a refusal
   listing them; `CODE_SIGNING_ALLOWED=NO`; DerivedData in mutastic's folder. macOS and
   iOS-simulator destinations; watchOS, tvOS and visionOS refused by name. Swift Testing in
   Xcode 16 and later, and XCTest.
5. **Surface, docs and release.** Every command and output to the contract, with registered
   differences. Swift tabs, a quick start, install and differences in the docs; the plugin's skill.
   The release: a candidate on the corpus, then the release itself, in the train's order.

## A contract for more than two editions

The editions' contract was shaped by two editions. Before any Swift code depends on it:

1. **One reference behaviour, and deviations against it.** Each entry states the behaviour once; a
   difference names only the editions that deviate and what they do instead.
2. **A binding block per edition,** holding everything language-specific: the target selector
   (Gradle or Maven module, Cargo package, SwiftPM product or Xcode scheme), the build tools and
   their error names, source globs, the test libraries, arid patterns. A new language adds one
   block and its fixtures.
3. **Adoption per edition, not lockstep.** A contract change lands once, with each edition's
   state: implemented, or pending with a target version. No edition releases with a pending entry
   it hasn't registered, and Swift's first release has none.
4. **One conformance suite, a fixture per language.** The scenarios are written once, and each
   edition supplies the same domain fixture, the pricing sample, in its language. Captures are
   compared on every contract change, and fail rather than warn.

Done when adding a fourth edition is a binding block, a fixture, a pin and a differences list,
with no shared entry edited.

## Keeping the Mac out of the critical path

macOS runners are slow and scarce. Most of the Swift edition doesn't need one: the spike ran the
engine, site discovery, the SwiftSyntax helper, SwiftPM, Swift Testing, XCTest and the event stream
on Linux. Only Xcode, Apple-only frameworks and macOS's test launcher need a Mac.

1. **Design for Linux first.** The Xcode and macOS code sits behind one module with a narrow
   interface. Everything else is built and tested on Linux.
2. **Record once on a Mac, test on Linux.** `xcodebuild` output, `.xctestrun` plists, `xcrun
   simctl` listings and Xcode's errors are recorded as fixtures on a Mac, so the parsing and the
   refusals are unit-tested on Linux, and recorded again when a new Xcode lands.
3. **Pull requests run Linux only, unless macOS code changed.** A first job decides, from the
   paths changed, whether a macOS job is needed; the required check passes when it's skipped, so
   the merge queue still works.
4. **macOS runs where it pays:** the nightly corpus (Xcode projects, the iOS simulator, macOS-only
   packages), the release candidate and the release build. Simulator runs stay out of pull
   requests.
5. **The SwiftSyntax helper is built once per change, not per run.** Its macOS release build takes
   about 10 minutes, so it's cached by a hash of its source and rebuilt only when that changes.
6. **Make the repository public on release,** which ends the minute multiplier.

**Budget to watch:** macOS minutes per week, reported with the nightly, so a change that makes them
grow shows the day it lands.

## Risks

- **Xcode on CI:** macOS runners only, slow simulators, and Xcode versions moving under the runner
  image. Xcode is pinned, and simulator runs are kept to the nightly.
- **XCTest output** has no event stream like Swift Testing's, so reading it is less exact, and test
  names and crash blame need their own samples.
- **Compile time:** the spike's flat cost of about 5% for every mutant in one build held on two
  packages; large apps may differ.
- **The carve** of the Rust edition into library crates is the critical path, and it touches the
  Rust edition mid-train.
