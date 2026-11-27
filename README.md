# mutastic for Swift

*Find out whether your tests, or your agent's, actually check anything, in Swift.*

> **Private and pre-release.** This repository is being built and isn't released: nothing here is
> promised yet, and the command says so when you run it. It becomes public with its first release.

## Why

Coverage says a line ran, not that a test would notice if it were wrong. A Swift suite can reach
every line and still pass with `>=` turned into `>`, a `guard` taken out, or a `??` default
dropped, and tests a coding agent writes to get a task done can do the same. mutastic finds those
places, says which input would tell the code apart from the change, and gives a command that
passes once a test does. You, or your agent, can close the gap while still in the code, rather
than finding it in review.

mutastic already does this for Java and Rust. Swift developers mostly have Xcode apps tested with
XCTest, as well as SwiftPM packages with Swift Testing, so the Swift edition takes both from its
first release, on macOS and Linux.

## What this repository is

The Swift edition of [mutastic](https://mutastic.io), a mutation-testing tool. It makes small
changes to your code and runs your tests against each one; a change no test notices is a **missed
mutant**, a place your tests run but don't check. Every mutant goes into one copy of your project,
behind a switch, so a single build holds them all.

- `crates/` is the engine and the command, in Rust, sharing the family's library crates with
  [the Rust edition](https://github.com/mutastic/mutastic-rs).
- `helper/` is the site finder, a small SwiftPM package over SwiftSyntax, shipped prebuilt.
- `samples/pricing` is the editions' shared sample, so their cards read side by side.
- `corpus/corpus.yaml` pins the public projects every release will be checked against.

**[The plan](docs/plan.md)** says what the first release has to do, and in what order it's built.
[ARCHITECTURE.md](ARCHITECTURE.md) is how it's built, [AGENTS.md](AGENTS.md) the conventions, and
[CONTRIBUTING.md](CONTRIBUTING.md) how to work on it: `just check` runs everything a pull request
needs.

## Licence

[Apache License 2.0](LICENSE).
