# Running on your project

A sample that works is one thing; your own project is the one that matters. This page is what the
Swift edition takes, what it needs from your project, and where it puts its files, so a first run
on your code goes the way the sample's did.

## What it runs on

- **SwiftPM packages:** a directory with a `Package.swift`. mutastic builds it with `swift build`
  and runs its test targets.
- **Xcode projects and workspaces:** a directory with an `.xcodeproj` or an `.xcworkspace`, on a
  Mac. Their tests run on macOS or in the iOS Simulator. See [Xcode projects](concepts/xcode.md).
- **Swift Testing and XCTest,** alone or both in one test target.
- **macOS and Linux.** A package that imports a module `swift build` doesn't have on the platform
  it runs on, UIKit say, is refused as `apple-only-on-linux`, naming the module, and offering
  the Xcode project beside it when there is one.

Give the project's directory, or run it from inside:

```sh
mutastic run path/to/package
```

A directory with both a `Package.swift` and an Xcode project runs the one with tests; when both
have them, mutastic stops and asks, and `--build-system=swiftpm` or `--build-system=xcode`
chooses.

## Build arguments

A package that needs something to build, a define or a trait, say, gets what follows `--` on the
line, for `swift build`:

```sh
mutastic run -- -Xswiftc -DPOSTGRES --traits Redis
```

`MUTASTIC_BUILD_ARGS` does the same where the command line can't, such as in CI. The tests don't
get these arguments, and no command mutastic offers repeats them, so a secret goes in the variable
rather than after `--`. `mutastic.yaml`'s `build:` `args:` keeps them for every run.

## Tests that can't run here

A test that needs a server, a fixed port or a race to go its way can't judge a mutant. Leave it
out by its name as a run shows it:

```sh
mutastic run --exclude-tests="PricingTests.smallOrdersPayFullPrice()"
```

`mutastic.yaml`'s `exclude-tests:` leaves one out of every run, with its reason, and the summary
names what was left out.

## Time limits

A test that hangs with a mutant in is stopped at its limit, set from how long its tests took
without any mutant, and the mutant is timed out.

A time limit kills with `SIGKILL`, never `SIGTERM`, and a script that wraps Swift tests in a time
limit of its own (a CI step's, a measurement's) must do the same: `timeout -s KILL 120 swift
test`, not `timeout 120 swift test`. A package's tests may treat `SIGTERM` as a graceful shutdown,
as swift-service-lifecycle's do, so it may not end a test that hangs, and the wrapper's limit
doesn't hold.

## Where its files go

Everything a run writes is under `.build/mutastic` in your project: the copy it builds, the run's
reports (`mutation.json` and `mutation.html`), its record of the last run, and the tests' output
(`tests.log`). An Xcode project's build goes there too, in `derived-data`, never in your own
DerivedData. Your sources are never changed: every mutant is written into the copy.

## Output

The cards are for people at a terminal. `--format` chooses another: `agent` for a coding agent,
`jsonl` for tools, and `brief`, `concise` or `grouped` for less. `--report` writes `json`, `html`
or `sarif` as well. [Commands](reference/commands.md) has every option.
