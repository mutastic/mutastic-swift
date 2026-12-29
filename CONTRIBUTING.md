# Contributing to mutastic for Swift

This page is how work on the Swift edition is done, so that it reads the same as in the Rust and
Java editions. To use mutastic rather than work on it, [Installing mutastic](docs/install.md) is
the page.

## Reporting a bug or asking for something

Open an [issue](https://github.com/mutastic/mutastic-swift/issues/new/choose). For a bug, the form
asks for what helps most: `mutastic --version`, `swift --version` (and `xcodebuild -version` for an
Xcode project), whether it was a package or an Xcode project, the command and what it printed. A
small package or project that shows the problem is best of all.

For a security problem, don't open an issue: see [SECURITY.md](SECURITY.md).

Everyone taking part in issues, pull requests and discussions agrees to the
[Code of Conduct](CODE_OF_CONDUCT.md). To report a breach of it, see its
[Enforcement](CODE_OF_CONDUCT.md#enforcement) section.

## Setting up

You need:

- the Rust toolchain [rust-toolchain.toml](rust-toolchain.toml) pins, with `rustfmt` and `clippy`:
  rustup installs it the first time `cargo` runs here;
- Swift 6.0 or later, with `swift format` (in every Swift 6 toolchain): CI uses 6.3.3, on Linux in
  the official `swift:6.3.3` image;
- [SwiftLint](https://github.com/realm/SwiftLint) (`brew install swiftlint`; on Linux, its release's
  `swiftlint_linux_*.zip`);
- [just](https://just.systems) 1.59.0 or later.

```sh
git clone https://github.com/mutastic/mutastic-swift.git
cd mutastic-swift
just setup
just check
```

`just setup` turns on the commit message hook, once per clone. `just check` runs everything a pull
request needs to pass: the format, every lint as an error and the tests, of the Rust engine and
the Swift helper and samples. The first run builds SwiftSyntax, which takes a few minutes; later
ones reuse it.

## Commands

The everyday jobs are recipes in the [justfile](justfile), a word each, meaning the same in all
three editions: `just --list` shows them. Each is a line or two over cargo, swift or a script, so
the work can still be done without it.

| Verb | What it does |
|---|---|
| `setup` | Turns on the commit message hook |
| `start-here` | Says what this repository is, how to try it and where things are |
| `build` | Compiles the engine and the helper |
| `run` | Checks the Rust and Swift toolchains, builds the site finder and the engine, and runs mutastic: `just run`, `just run <dir>`, `just run --option` or `just run <command> [args]`, on `samples/pricing` unless an argument names a package. What follows `--` is `swift build`'s |
| `bench` | How long mutastic takes, scenario by scenario: `just bench since` for one, `--slow` for a larger project too |
| `lock` | Writes `Cargo.lock` and each package's `Package.resolved` again, after changing a version |
| `fmt` | Formats the Rust and the Swift |
| `lint` | The format and every lint as errors: rustfmt, Clippy, swift-format and SwiftLint |
| `clippy` | Clippy alone, warnings as errors |
| `test` | The engine's tests, then the helper's and the samples' |
| `check` | `lint` and `test`: everything a pull request needs |
| `ci` | What CI runs |
| `audit` | The Rust dependencies' advisories, licences and sources, with cargo-deny |
| `contract` | This edition against the editions' contract at its newest pin |
| `docs-check` | The README, CONTRIBUTING, the changelog and the files every edition has, against the contract's docs requirements |
| `sanitize address`, `sanitize thread` | The helper's tests under AddressSanitizer or ThreadSanitizer |
| `changelog-check`, `changelog-preview` | The changelog's entries checked, and the next release's section |
| `merge` | Merges a pull request, its message checked first |
| `justfile-check` | The justfile's format, and that its verbs are those `.github/just-verbs.txt` lists |

After adding or removing a recipe, run `just --summary | tr ' ' '\n' > .github/just-verbs.txt`:
people and agents type these words, so none goes or comes unseen.

## Making a change

- **Follow [AGENTS.md](AGENTS.md).** It's the conventions the code is held to and why, including
  where Xcode and macOS code goes and how to run its tests on a Mac, as no pull request does.
- **Tests:** a change in behaviour comes with a test that fails without it.
- **The changelog:** a change someone using mutastic would notice gets an entry, as a file of its
  own in `changes/<section>/` ([changes/README.md](changes/README.md)). Don't edit `CHANGELOG.md`:
  a release gathers the files into it.
- **Dependencies:** commit `Cargo.lock` and `Package.resolved` with the change (`just lock`). A new
  Rust dependency's licence must be one [deny.toml](deny.toml) allows.
- **Stopping a test process by time:** use `timeout -s KILL`, never plain `timeout`. Its SIGTERM is
  one a project's tests may handle themselves: swift-service-lifecycle's take it as the signal to
  shut down gracefully, and a mutant that breaks shutdown then runs until it's killed another way.
  mutastic's own runs kill with SIGKILL.

## Keeping the editions level

The Swift, Rust and Java editions are held to one contract, `mutastic.contract/v1`, kept in the Java
repository at
[`docs/public/contract/v1.json`](https://github.com/mutastic/mutastic/blob/main/docs/public/contract/v1.json).
It holds what every edition must agree on (the command line, error codes and exit codes, help's
layout, the summary's rows, the agent format's lines, the events' and mutation.json's key paths,
the schemas by hash, and what each edition's docs owe), each edition's binding, `editions.swift`
for this one, and a `differences` list: each way an edition differs, as `engine` (with a reason),
`dated` (with an `until`) or `pending` (with an issue and a target).
[Keeping the editions level](https://github.com/mutastic/mutastic/blob/main/CONTRIBUTING.md#keeping-the-editions-level)
in the Java repository says how it works.

- **The check** is `crates/mutastic-swift/tests/contract.rs` (`just contract`). It runs the built
  binary on a copy of `samples/pricing`, and fails on any difference the contract doesn't record
  for `swift`, and on a recorded one that has gone ("now matches").
- **The docs** are checked by `just docs-check` (`scripts/docs-check.sh`): the files every edition
  has, the README's headings, links and output, these headings, and the latest release in the
  changelog. It runs the contract's own check, fetched at the pin.
- **The pin.** Both read the contract at a commit of the Java repository: the newest pin in
  [`contract/pins`](contract/pins), one file to a pull request, so no two conflict
  ([contract/README.md](contract/README.md)). `MUTASTIC_CONTRACT=<file> just contract` checks
  against a working copy instead, while a contract change is being written.
- **Adding an option, or closing a gap:** change the contract in a mutastic pull request first
  (the option, or `swift` taken out of its pending entry), then pin that merge commit in the pull
  request that changes mutastic-swift: `just pin-contract <slug>` adds its pin, and `just contract`
  runs the check.

## The corpus

The samples hold the shapes we thought of; the bugs that matter turn up in the ones people write.
So every night, and before every release, mutastic runs on a corpus of real Swift projects,
[corpus/corpus.yaml](corpus/corpus.yaml), each pinned to a commit
([.github/workflows/corpus.yml](.github/workflows/corpus.yml)):

- **Where:** each SwiftPM package on Linux, on Swift 6.3.3 and 6.4.4, and a few on a Mac with Xcode
  27.3. An Xcode project runs only when it's asked for by name, on `macos-6.4.4`:
  `gh workflow run corpus.yml -f only=<name> -f platforms=macos-6.4.4`.
- **What a job does:** it clones the project, runs its own `swift test`, then a share of its mutants
  as events and again for an agent. It passes when what the corpus expects of it holds: a score,
  the refusal it names, or the known gap it fails with today. A project whose own tests fail
  twice running is red itself, and isn't mutastic's failure.
- **The table** on the run's page has every project against the last good night. The run is red
  when a project that was good then fails now, or when a known gap's project scores.
- **A whole run** does every mutant, not a share:
  `gh workflow run corpus.yml -f whole=true -f platforms=linux-6.4.4`, with `-f only=<name>` for one
  project. Each project is split into the `parts` its entry says, and the table says whether they
  came to all its mutants. It takes hours.
- **Adding a project:** pick one for a shape the others don't cover, and say which in `shapes`. Pin
  a commit, the whole hash, a release's where there is one. Set `shard` so a share is 30 to 60
  mutants, and `expect`. Then run the workflow on your branch for it alone:
  `gh workflow run corpus.yml --ref <branch> -f only=<name>`. The header of corpus.yaml says what
  each field means.
- **Every corpus failure becomes a sample or a test.** The pull request that fixes one adds the
  smallest package that shows it, so the tests catch it from then on, not only the night.
- **Corpus projects are other people's code:** they're cloned, built and run in GitHub Actions
  only. `just corpus <name> <platform>` runs one as its job does, and on your machine it runs only
  an entry whose `git` is a `file://` URL, a fixture standing in for a project, from a corpus file
  `CORPUS_FILE` names. Never name a private project in the repository, a commit or a pull request.

## Pull requests

- One change per pull request, with a description of what it changes and why. The template asks.
- CI must pass.

## Commit messages

[Conventional Commits](https://www.conventionalcommits.org) and 42/72:

- **Subject:** `type(scope): subject`, at most 42 characters, imperative ("add", not "adds" or
  "added") and lower case, no full stop at the end.
- **Type:** `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore` or `revert`.
  A breaking change adds `!` before the colon, or a `BREAKING CHANGE:` footer.
- **Scope:** optional and lower case: `engine`, `helper`, `cli`, `xcode`, `samples`, `corpus`,
  `docs`, `ci` or `release`. Leave it out when a change spans several.
- **Body:** after a blank line, wrapped at 72, saying why: what was wrong or missing, and what the
  change does about it. URLs, indented or fenced code, and trailers such as `Co-Authored-By:`
  (last) may run longer.

```text
build: add the SwiftSyntax helper and a sample

The engine finds mutants with SwiftSyntax, never tree-sitter-swift,
which ignored precedence in the spike and wrote a wrong mutant that
compiled. So the parser is a small SwiftPM package that the Rust engine
will call and read JSON from.
```

`.githooks/commit-msg` checks each message as you commit, and lets merge, revert, `fixup!` and
`squash!` commits through as git writes them. CI runs the same check on each new commit
(`.githooks/check-commits`); `sh .githooks/test-commit-msg` tests the hook. The hooks are
mutastic-rs's, copied as they are: keep them the same.

A pull request is squash-merged, and its title and " (#<number>)" become the subject on `main`,
where the check counts the whole line: at most 44 characters for #10 to #99, 43 from #100. CI
checks it (`.githooks/check-title`), again whenever the title is edited.

Merge with `just merge` (`.githooks/merge-pr`), not `gh pr merge` by hand. It writes the subject
from the title, takes the body from a file (wrapped at 72) or leaves it empty, checks the whole
message with `commit-msg`, and merges once every check has passed: through the merge queue when
`main` has one, straight away otherwise.

```sh
just merge 12                   # subject "<title> (#12)", no body
just merge 12 body.txt          # with a body that says why
just merge 12 body.txt --wait   # with a merge queue: wait for it to land on main
```

## Licence

mutastic is under the [Apache License 2.0](LICENSE). Contributions are accepted under the same
licence: by opening a pull request, you agree yours is offered under it.
