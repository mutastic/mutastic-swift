# Contributing to mutastic for Swift

This page is how work on the Swift edition is done, so that it reads the same as in the Rust and
Java editions. To use mutastic rather than work on it, [Installing mutastic](docs/install.md) is
the page.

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
| `lock` | Writes `Cargo.lock` and each package's `Package.resolved` again, after changing a version |
| `fmt` | Formats the Rust and the Swift |
| `lint` | The format and every lint as errors: rustfmt, Clippy, swift-format and SwiftLint |
| `clippy` | Clippy alone, warnings as errors |
| `test` | The engine's tests, then the helper's and the samples' |
| `check` | `lint` and `test`: everything a pull request needs |
| `ci` | What CI runs |
| `audit` | The Rust dependencies' advisories, licences and sources, with cargo-deny |
| `sanitize address`, `sanitize thread` | The helper's tests under AddressSanitizer or ThreadSanitizer |
| `changelog-check`, `changelog-preview` | The changelog's entries checked, and the next release's section |
| `merge` | Merges a pull request, its message checked first |
| `justfile-check` | The justfile's format, and that its verbs are those `.github/just-verbs.txt` lists |

After adding or removing a recipe, run `just --summary | tr ' ' '\n' > .github/just-verbs.txt`:
people and agents type these words, so none goes or comes unseen.

## Making a change

- **Follow [AGENTS.md](AGENTS.md).** It's the conventions the code is held to and why, including
  where Xcode and macOS code goes so that most pull requests need no Mac.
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

## Pull requests

- One change per pull request, with a description of what it changes and why. The template asks.
- CI must pass.

## Commit messages

[Conventional Commits](https://www.conventionalcommits.org) and 50/72:

- **Subject:** `type(scope): subject`, at most 50 characters, imperative ("add", not "adds" or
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
