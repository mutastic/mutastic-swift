# mutastic for Swift

*Find out whether your tests, or your agent's, actually check anything, in Swift.*

[![CI](https://github.com/mutastic/mutastic-swift/actions/workflows/ci.yml/badge.svg)](https://github.com/mutastic/mutastic-swift/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/licence-Apache%202.0-blue)](LICENSE)

This is the Swift edition of [mutastic](https://mutastic.io), a mutation-testing tool, for SwiftPM
packages and Xcode projects. It makes small changes to your code, such as `>=` to `>`, and runs
your tests against each one. A change no test notices is a **missed mutant**: a place your tests
run but don't check. For each one, mutastic shows the inputs your tests used, suggests the test
that would catch it, and gives the command that proves the fix.

**[Website](https://mutastic.io/)** ·
[Documentation](https://docs.mutastic.io/swift/) ·
[Getting started](docs/getting-started.md) ·
[Commands](docs/reference/commands.md) ·
[Java edition](https://github.com/mutastic/mutastic) ·
[Rust edition](https://github.com/mutastic/mutastic-rs)

## What it looks like

On `samples/pricing`, the editions' shared sample, whose tests reach every line:

<!-- output: getting-started/run -->
```text
  ✗ MISSED  no test checks discount() at total == 100
    ┌─ Sources/Pricing/Pricing.swift:12
    │
 11 │   public func discount(total: Int) -> Int {
 12 │     if total >= 100 {
    │              ^^ >= changed to >
 13 │       return total / 10
    │
    = mutant  - if total >= 100 {
              + if total > 100 {
    = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary
    = note: every test calls discount() away from the boundary
            inputs seen: 50, 250 (none is 100)
            covered by PricingTests.bigOrdersGetTenPercentOff(), PricingTests.smallOrdersPayFullPrice() (all 2 covering tests still pass)
    = help: test discount() with total = 100 and assert the result

            // in Tests/PricingTests/PricingTests.swift
            @Test func discountAtTheTotalEdge() {
              #expect(Pricing().discount(total: 100) == 10) // today 10 · with this mutant 0
            }
            check today's value is the one you intend: the test pins what the code does now

    done when  mutastic verify m86f9a31d samples/pricing passes
    reproduce  mutastic run --only=m86f9a31d samples/pricing
    or ignore  mutastic ignore m86f9a31d --reason="<why>" samples/pricing
```

Add the suggested test, once you've checked today's value is the one you want, then prove it:

```sh
mutastic verify m86f9a31d samples/pricing
```

<!-- output: getting-started/verify -->
```text
mutastic: m86f9a31d is caught by PricingTests.discountAtTheTotalEdge()
```

## Install

On macOS or Linux, with Swift 6.0 or later:

```sh
curl -fsSL https://mutastic.io/install.sh | sh
mutastic run
```

`mutastic run` in a SwiftPM package or an Xcode project fetches the Swift edition the first time,
checked against its release's `SHA256SUMS`. [Installing mutastic](docs/install.md) has the details,
and [the docs](https://docs.mutastic.io/swift/) the rest.

## Why

Coverage says a line ran, not that a test would notice if it were wrong. A Swift suite can reach
every line and still pass with `>=` turned into `>`, a `guard` taken out, or a `??` default
dropped, and tests a coding agent writes to get a task done can do the same. mutastic finds those
places, says which input would tell the code apart from the change, and gives a command that
passes once a test does. You, or your agent, can close the gap while still in the code, rather
than finding it in review.

mutastic does this for Java and Rust too. Swift developers mostly have Xcode apps tested with
XCTest, as well as SwiftPM packages with Swift Testing, so the Swift edition takes both, on macOS
and Linux.

## Status

The Swift edition runs SwiftPM packages, and Xcode projects and workspaces by their scheme, on
macOS and on Linux, with Swift Testing and XCTest tests. Every mutant goes into one copy of your
project, behind a switch, so a single build holds them all. The commands and options, the cards,
the formats and reports, mutant ids, `mutastic.yaml`, baselines, ignores, the gate and `next` are
the other editions', with Swift's own operators beside the shared ones. It has no filter or
operator plugins yet: [Differences from the Java edition](docs/differences-from-java.md) says what
else differs. Each release's changes are in the [changelog](CHANGELOG.md).

## What this repository is

- `crates/` is the engine and the command, in Rust, sharing the family's library crates with
  [the Rust edition](https://github.com/mutastic/mutastic-rs).
- `helper/` is the site finder, a small SwiftPM package over SwiftSyntax, shipped prebuilt.
- `samples/pricing` is the editions' shared sample, so their cards read side by side.
- `corpus/corpus.yaml` pins the public projects every release is checked against.

[The plan](docs/plan.md) says what the first release had to do, and in what order it was built.

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). In short, the
build's commands are [just](https://just.systems) recipes (`just --list`), and `just check` runs
everything a pull request needs to pass; [AGENTS.md](AGENTS.md) has the conventions the code is
held to, [ARCHITECTURE.md](ARCHITECTURE.md) how it's built, and [RELEASING.md](RELEASING.md) how a
release is made. To report a vulnerability, see [SECURITY.md](SECURITY.md). Everyone taking part
agrees to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Licence

[Apache License 2.0](LICENSE). To cite mutastic for Swift, use [CITATION.cff](CITATION.cff), or
GitHub's *Cite this repository*.
