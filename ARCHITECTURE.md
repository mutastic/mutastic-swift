# Architecture

How mutastic for Swift is built, for people working on it. For the conventions the code is held
to, see [AGENTS.md](AGENTS.md). The engine isn't written yet: this page says where its pieces will
go, and holds the boundaries from the first module on.

## The shape

mutastic for Swift takes the Rust edition's design: every mutant goes into one copy of the
project, behind a switch, so a single build holds them all and each test run picks the live one.

1. **The project.** SwiftPM packages, read from `swift package describe --type json` rather than
   by parsing `Package.swift`; and Xcode projects and workspaces, their schemes and destinations.
2. **Mutants.** The site finder, `helper/`, parses each source file with SwiftSyntax, folds its
   operators by precedence with SwiftOperators, and prints the sites as JSON. It's Swift, shipped
   prebuilt for each platform, and the Rust engine runs it as a process.
3. **One build.** Each mutant's arm is a whole statement or initializer, `if __mutastic.on(7) {
   S' } else { S }`, so no expression holds two mutants. A mutant that doesn't compile is withdrawn
   as unviable, with the compiler's reason, and the copy is built again.
4. **Running tests.** For SwiftPM, the test binary is run directly, reading Swift Testing's event
   stream and XCTest's output. For Xcode, `xcodebuild build-for-testing` once, then
   `test-without-building` with `-only-testing` per test.
5. **The report.** The family's formats, cards and events, from the library crates mutastic-rs
   shares, taken by git tag.

## Where things go

| Path | What it is |
|---|---|
| `crates/mutastic-swift` | The engine and the command, Rust |
| `crates/*/src/xcode/` | Everything that needs Xcode or macOS, behind one narrow interface. CI's macOS job runs on a pull request and in the merge queue only when this changes |
| `helper/` | The SwiftSyntax site finder, a SwiftPM package: `SiteFinder`, the library, and `synsites`, the executable |
| `helper/Sources/**/Darwin*` | The helper's macOS-only code, if it ever needs any; macOS CI runs when it changes |
| `samples/` | Swift projects the tests run mutastic on: `pricing`, the editions' shared sample |

## Layers

The engine is one crate, so nothing in Cargo stops the engine from reaching up into the report,
or the project's model from reaching into the engine; and once one module reaches up, the two can
only change together. So each module is in a layer, and uses only the modules in its own layer and
those below it. Modules in one layer may use each other. `tests/layers.rs` reads this table and
every `crate::` path in each module's files, and fails on one that reaches up, naming the file and
line, and on a module the table doesn't place. A new module goes in the lowest layer that has
everything it uses.

| Layer | Modules | What they are |
|---|---|---|
| command | `cli` | The command line: what's typed, and the exit status |
| tests | `runner`, `xcode` | Running the tests, and reading what each library says they did; `xcode`, what needs macOS |
| project | `project` | The package: the copy its mutants are built in |
| base | `failure` | Errors, written as the family writes them |

Layers to come, as the engine grows, from the Rust edition's: output (the formats and the
progress line), run (coverage and the mutants side by side), build (the one build), and project
(the package, its mutants and its settings).

## Running tests

The engine asks one thing of the test runners, whichever build system and library: run these tests
against mutant N, within these limits, and say what each did. The answer is a `runner::Report`:

- each test's `TestResult`, its `TestId` (the library and the library's own name for it) and its
  `Outcome`: passed, failed with what each issue says, skipped with why, or unfinished;
- whether the run reached its end. One that didn't crashed, whatever its tests say, and the tests
  it left unfinished are the ones to run again one at a time to name the one that crashed it.

Each library has a reader that gives that report from its own output: `runner::swift_testing`
reads Swift Testing's event stream, versions 0 to 2. XCTest's tests never reach that stream, so
`runner::xctest` reads XCTest's own output: the xUnit file `swift test --parallel` writes, which
has XCTest's tests only with `--parallel` and no word for a skip, and what XCTest prints when the
test binary is run directly, the fallback, which names a skip.

`runner::binary` runs a SwiftPM package's test binary directly, without `swift test`'s start-up:
on Linux the `.xctest` executable, once for each library, Swift Testing's tests selected each by a
`--filter` of its whole ID and XCTest's as one comma-separated argument. On macOS the bundle is
loaded by `swiftpm-testing-helper`, which `xcode::testing_helper` runs with the platform's
frameworks, private ones too, on `DYLD_FRAMEWORK_PATH`.

A run that crashed is followed by crash blame, `runner::blame`: each test it left unfinished or
never reached runs again on its own, and the one that crashes alone is the one that crashed the
run, `Outcome::Crashed`.

Every run may be given a time limit, past which it's killed and its running tests are
`Outcome::TimedOut`. The baseline, `runner::baseline`, runs every test against the unmutated build
first: a red one stops the run, naming its failing, hanging and crashed tests, and a green one sets
each mutant's limit from what its tests took. A run that started no test judged nothing: never a
catch, and never a survivor.

## Tests

| Where | What it holds |
|---|---|
| `#[cfg(test)]` modules in `src/` | Unit tests, beside the code |
| `crates/mutastic-swift/tests/not_yet.rs` | The command, run as a person runs it |
| `crates/mutastic-swift/tests/layers.rs` | Each module uses only its own layer and those below, as [Layers](#layers) has them |
| `helper/Tests/` | The site finder's tests, with Swift Testing |
| `samples/pricing/Tests/` | The sample's own tests, which mutastic will run |
