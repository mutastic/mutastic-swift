# Working on mutastic for Swift

mutastic for Swift is the Swift edition of mutastic, a mutation-testing tool. Read the
[README](README.md) for what it does, [the plan](docs/plan.md) for what its first release had to
do, and [ARCHITECTURE.md](ARCHITECTURE.md) for how it's built. This file is the conventions the code is
held to, and why. Some are enforced by CI; the rest are judgement, written down so they're
designed around rather than met as a failure in review.

Use `just <verb>`: `just --list` shows them. Run `just check` before a pull request; `just ci` is
what CI runs. Call `cargo` or `swift` directly only when no recipe exists. The words are the same
in the Rust and Java editions, so a command learned there works here.

## Build

```sh
just setup              # once per clone: the commit message hook
just check              # the format, every lint as an error, and the tests, of both halves
just fmt                # format the Rust and the Swift
just lint               # the format and every lint, without the tests
just test               # the engine's tests, then the helper's and the samples'
just sanitize address   # the helper's tests under AddressSanitizer (or thread)
just lock               # after changing a version: Cargo.lock and Package.resolved
```

The repository has two halves. The engine and the command are Rust, in `crates/`. The site finder
is Swift, `helper/`, a SwiftPM package over SwiftSyntax that the engine will call and read JSON
from. `samples/` holds the Swift projects the tests run mutastic on.

You need the Rust toolchain `rust-toolchain.toml` pins (rustup installs it on first use), Swift 6.0
or later (6.3.3 is what CI uses), SwiftLint and [just](https://just.systems) 1.59.0 or later.

## Linux first

macOS runners are slow and scarce. Most of the Swift edition doesn't need one: the engine, the
helper, SwiftPM, Swift Testing and XCTest all run on Linux. So:

- **Xcode and macOS code lives in one place:** `crates/*/src/xcode/` in Rust, and files named
  `Darwin*` under `helper/Sources/` in Swift. CI's macOS job runs on a pull request, and in the
  merge queue, only when one of those changes, and never again on the push to main; everything else
  is built and tested on Linux alone, and the nightly runs macOS whatever changed.
- **Record on a Mac, test on Linux.** What `xcodebuild`, `xcrun simctl` and Xcode's errors print is
  recorded once on a Mac as fixtures, so parsing it and refusing on it are tested on Linux.
- **Simulators stay out of pull requests:** they run in the nightly.

## Code conventions

Formatting is rustfmt's and swift-format's, each with its defaults: that is the spec, not taste
([the Rust Style Guide](https://doc.rust-lang.org/style-guide/); swift-format's defaults, 2 spaces
and 100 columns, in `.swift-format`).

1. Every warning fails the build: `cargo clippy -- -D warnings`, `swift format lint --strict` and
   `swiftlint lint --strict`. A warning nobody acts on hides the next one.
2. One formatter per language. Layout is not a conversation.
3. A snippet must stand alone. Code is read without its imports or its file — in a review, a
   chat, an article. Prefer the form that survives being torn out.
4. Limits are set where the code already is, then held. Here they were set before the code, from
   "Code That Sparks Joy for Readers": a function of at most 60 lines, at most 5 arguments, and in
   Rust blocks nested at most 4 deep (`clippy.toml`). Swift's are the same numbers for now,
   provisional until Swift's own article sets them (`.swiftlint.yml`). Never lower a floor or raise
   a limit to make a build pass: fix what moved it.
5. When something grows past what reads well, split it and name the pieces.
6. When you switch a lint off, write the reason beside it, not in a config file. In Rust,
   `#[expect(lint, reason = "…")]`, so one that stops firing says so. In Swift,
   `// swiftlint:disable:next rule - the reason`; a disable without one fails the lint.
7. Name and structure carefully; let the formatter handle whitespace. Identifiers and shape change
   what a reader and a model understand. Indentation changes neither.
8. Boundaries are asserted in tests, not described in comments: `tests/layers.rs` holds the
   modules to [ARCHITECTURE.md](ARCHITECTURE.md)'s layers.
9. A test that skips when its inputs are missing has checked nothing. Let the everyday task skip;
   make CI run one that fails.
10. A line should read as a sentence. Name locals for what they hold.
11. No unsafe code in the engine (`unsafe_code = "forbid"`), and no `unwrap` outside tests. In
    Swift, no force unwrap outside tests (`force_unwrapping`); a test uses `#require`.
12. Never panic or trap on a user's source. Bytes that aren't UTF-8, and AppleDouble `._*` files
    copied from a Mac, are skipped or replaced, not a crash: the spike's finder crashed on both.
13. Commits follow Conventional Commits and 42/72: `type(scope): subject` in at most 42
    characters, imperative and lower case; a blank line; then a body wrapped at 72 that says why.
    The diff already says what.

    The types are `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore` and
    `revert`, with `!` or a `BREAKING CHANGE:` footer for a breaking change. The scope, optional,
    is the area: `engine`, `helper`, `cli`, `xcode`, `samples`, `corpus`, `docs`, `ci` or
    `release`. `.githooks/commit-msg` checks each message (`just setup` turns it on), and CI checks
    every new commit.

    A pull request's title becomes its squash merge's subject with " (#<number>)" added, so keep
    it to 44 characters (43 from #100); CI checks it. Merge with `just merge <number>
    [body-file]` (`.githooks/merge-pr`), never `gh pr merge` by hand: it checks the whole message,
    body wrapped at 72, and merges once CI is green, through the merge queue when main has one.
    See [CONTRIBUTING.md](CONTRIBUTING.md#pull-requests).

## mutastic's own rules

- **The words are the other editions'.** Where the editions say the same thing, say it the same
  way, so the agent plugins and their users read one product. The editions are held to one
  contract, kept in the Java repository; where Swift must differ, the difference is registered
  there with its reason.
- **Errors end in commands.** An error is `mutastic: ` and one sentence naming what's wrong in the
  user's words, then where mutastic looked, and last the command to run, with the user's values,
  on stderr, exit 2. A refusal names the real culprit: no Swift toolchain, an Xcode that's too
  old, a scheme that's ambiguous, an Apple-only module on Linux.
- **A false catch is worse than a miss.** A crash of the test launcher, or a run in which no test
  started, is never a catch; a selected run that ran no tests is never a survivor.
- **A card says what its mutant does,** checked by running the mutant, across Swift's shapes:
  optionals, `guard`, `if let`, `switch`, `try?` and result builders.
- **Check claims against real projects,** not only the samples: `corpus/corpus.yaml` pins the
  public ones. Never name a private project in the repository, a commit or a pull request.
- **No new miss on a pull request's lines.** CI's `mutants` job runs mutastic-rs, pinned to one
  commit (`MUTASTIC_REV` in `mutants.yml`), on the engine's changed lines against
  `crates/mutastic-swift/.mutastic/baseline.yaml`. Fix a new miss with a test; the baseline is
  never rewritten to take one in, and a move of the pin retakes or prunes it. Main's required
  checks are in `scripts/protect-main.sh`: rename a required job there too, or no pull request
  can merge.
- **The changelog is files until a release.** An entry is `changes/<section>/<slug>.md`, the entry
  exactly as `CHANGELOG.md` will show it ([changes/README.md](changes/README.md)); never edit
  `CHANGELOG.md` outside a `chore(release)` commit.
