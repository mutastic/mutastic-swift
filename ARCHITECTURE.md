# Architecture

How mutastic for Swift is built, for people working on it. For the conventions the code is held
to, see [AGENTS.md](AGENTS.md). The engine runs a SwiftPM package's mutants end to end, on Linux
and macOS; this page says where its pieces are and will go, and holds the boundaries between them.

## The shape

mutastic for Swift takes the Rust edition's design: every mutant goes into one copy of the
project, behind a switch, so a single build holds them all and each test run picks the live one.

1. **The project.** SwiftPM packages, read from `swift package describe --type json` rather than
   by parsing `Package.swift`; and Xcode projects and workspaces, their schemes and destinations.
2. **Mutants.** The site finder, `helper/`, parses each source file with SwiftSyntax, folds its
   operators by precedence with SwiftOperators, and prints the sites as JSON
   ([The site finder](#the-site-finder)). It's Swift, shipped prebuilt for each platform, and the
   Rust engine runs it as a process.
3. **One build.** Each mutant's arm is a whole statement or initializer, `if __mutastic.on(7) {
   S' } else { S }`, so no expression holds two mutants. A mutant that doesn't compile is withdrawn
   as unviable, with the compiler's reason, and the copy is built again.
4. **Running tests.** For SwiftPM, the test binary is run directly, reading Swift Testing's event
   stream and XCTest's output. For Xcode, `xcodebuild build-for-testing` once, then
   `test-without-building` with `-only-testing` per test.
5. **The report.** The family's formats, cards and events, from the library crates mutastic-rs
   shares, taken by git tag.

## The core

What every edition shares, its model of a run and the traits a run's parts implement, is
mutastic-rs's `mutastic-core`, taken from its repository at a commit (`Cargo.toml`), and moved
forward on purpose. `run::parts` implements the four parts for SwiftPM, each by wrapping this
crate's own: `ProjectReader` reads the package with `swift package describe`, `SiteFinder` runs the
site finder, `Build` writes and settles the copy, and `TestRunner` lists and runs the bundle's
tests, one artifact for each library.

The run itself is the core's (`engine::run`), as the Rust edition's is: the build, the coverage
pass, each mutant against the tests that reach it on as many workers as `--workers` says, the
baseline's guard, the records and the report. `run::running` gives it what only Swift knows
(`Running`): how a catch and a crash read, which XCTest case was running, and the toolchain. Its
coverage is the runtime's: with `MUTASTIC_RECORD` naming a file, `__mutastic.on(n)` writes `h n`
there the first time mutant `n` is reached, which the core reads as the test's reach. In the
functions the core asks to record, a recorder at the body's start, `__mutastic.seen(3, [("total",
String(describing: total))]); `, writes `s 3 total=50` for each different call of function 3 with
its whole-number arguments, which the core reads as the inputs a test passed: a card's "inputs
seen". It writes no line break, goes in no arm's change, and works its values out only while
recording.

The core's mutant replaces its site with its replacement; a Swift mutant is written in an arm. So
a mutant's site is its arm's bytes, its replacement the arm with only its change, and its form the
arm's shape (a statement or a local's value is `Statement`, a condition `Expression`, an insert
`Insert`). A declaration's extension keeps the closures in it that hold mutants, so settle blames
an error outside every arm as before. A mutant's id is the core's, made from its file, its
declaration, its operator, its change, and which of the declaration's same changes it is.

What a run finds and does is the core's `Report`, and the core's reports print it: every format
and report file. `report` gives them what only the edition knows (`Reporting`): its docs, its arid
rules, a statement's extent (its lines) and how its operators rank. A comparison's, a connector's
or arithmetic's card quotes both sides of the operator, which the edition reads from the arm.

## Where things go

| Path | What it is |
|---|---|
| `crates/mutastic-swift` | The engine and the command, Rust |
| `crates/*/src/xcode/` | Everything that needs Xcode or macOS, behind one narrow interface. No pull request runs it: the nightly does, and by hand on a branch that changes it |
| `helper/` | The SwiftSyntax site finder, a SwiftPM package: `SiteFinder`, the library, and `synsites`, the executable. [The site finder](#the-site-finder) has what it prints |
| `helper/Fixtures/` | A Swift file per operator and per skip, each beside the JSON the finder must print for it |
| `helper/Sources/**/Darwin*` | The helper's macOS-only code, if it ever needs any; run the nightly by hand on a branch that changes it |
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
| command | `cli`, `commands`, `commanding`, `at` | The command line: what's typed, the exit status, and what the core's commands ask of the edition |
| output | `report` | What the core's reports take from the edition: its docs, arid rules and statements |
| run | `run` | A run end to end, through the core's: the edition, its parts and what only it knows |
| tests | `runner`, `xcode` | Running the tests, and reading what each library says they did; `xcode`, what needs macOS |
| build | `build` | The one build: the site finder's output read, and every mutant written into the copy |
| project | `project` | The package: the copy its mutants are built in, and an Xcode project or workspace read from its files (`project::xcode`) |
| base | `failure`, `scratch` | Errors, written as the family writes them; a temporary directory removed when dropped |

A layer to come, as the engine grows: the progress line.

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
frameworks, private ones too, on `DYLD_FRAMEWORK_PATH`. There XCTest finds a class by its
Objective-C runtime name, which for a class declared inside another type, or named with
`@objc(…)`, isn't the Swift name its listing gives: `xcode::runtime_names` reads those from the
binary's symbols, and the test is run by that name and shown by its Swift name. A `private` or
`fileprivate` class is listed with the address of the context it's private to, which moves from
run to run; it's run by its runtime name, which has its file's discriminator, and shown without
the address. Two private classes of a module with one name can't be told apart, so neither runs.
On Linux SwiftPM's test discovery skips a private class, so `swift test` never runs it there.
`run::private_classes` reads such classes from the test sources for the note a run ends with.

A run that crashed is followed by crash blame, `runner::blame`: each test it left unfinished or
never reached runs again on its own, and the one that crashes alone is the one that crashed the
run, `Outcome::Crashed`.

Every run may be given a time limit, past which it's killed and its running tests are
`Outcome::TimedOut`. The core's run does the baseline: every test against the unmutated build
first. A red one stops the run, and `run::red` says it as the other editions do: each failing test,
how it failed, and the command that runs it alone. A green one sets each mutant's limit from what its
tests took. A run that started no test judged nothing: never a catch, and never a survivor. These
readers are what the core's `TestRunner` stands on.

A time limit kills with `SIGKILL`, never `SIGTERM`, and so must a script that wraps Swift tests
in a time limit of its own (the corpus's, a measurement's, a CI step's): the docs' [Time
limits](docs/running.md#time-limits) say why.

## Tests

| Where | What it holds |
|---|---|
| `#[cfg(test)]` modules in `src/` | Unit tests, beside the code |
| `crates/mutastic-swift/tests/cli.rs` | The commands, run as a person runs them |
| `crates/mutastic-swift/tests/layers.rs` | Each module uses only its own layer and those below, as [Layers](#layers) has them |
| `helper/Tests/` | The site finder's tests, with Swift Testing: each fixture against its JSON, and what every site promises the engine |
| `samples/pricing/Tests/` | The sample's own tests, which mutastic will run |

## The site finder

The engine needs every mutant of a file before it can write the one build that holds them all, and
it can't parse Swift itself. So `synsites` parses it and prints each mutant's change, the arm the
engine writes it in, and the declaration it's in, as JSON. This section is the contract between
the two: the engine is built against it, and `helper/Fixtures/` holds an example of every field.

```sh
synsites [--compiler-version VERSION] [--sdk DIR] [--target [TARGET OPTIONS] FILE...]...
synsites --declarations FILE...
```

It prints one line of JSON per file, in the order given (JSON Lines).

- **`#if`s are decided target by target.** A branch the build leaves out gets no mutants, so what a
  target is built with decides which code has them. The engine reads it (`project/conditions.rs`)
  from the manifest: what it defines, the traits that are on, its language version and features,
  and a debug build's own `DEBUG`; or from an Xcode target's Debug settings, for the platform its
  tests run on.
- `--target` starts a target: the options after it hold for its files, up to the next.
- `--build-config` is its configuration, as `swiftc -frontend -parse -print-static-build-config`
  prints it with the target's flags.
- `--language-version`, `--define`, `--feature` and `--simulator` (`iOS`) say the same piece by piece, for a compiler older
  than Swift 6.3, which can't print one.
- `--compiler-version` is every target's: the compiler's version as `swift --version` names it,
  `6.2.4`, as the toolchain that builds the project needn't be the one that built `synsites`. It
  decides `#if compiler(>=…)` when `--build-config` isn't given. Without it, or with one that
  doesn't start with a number, the compiler is taken for 6.3.
- `--sdk` is every target's: the directory of the SDK they're built against, whose frameworks and
  Swift modules `#if canImport(…)` finds. Without it, or on Linux, it's a list of the finder's own.
- `--can-import` names a module `#if canImport(…)` finds, besides the platform's own: a target or
  product it depends on.
- Without any, the finder assumes the machine it runs on.
- A file that can't be read is a line that says so. Only a mistake in the arguments exits 2.

### A file

```json
{"schema": 1, "file": "Sources/Pricing/Pricing.swift", "sites": [], "inactive": 0, "unparsed": 0}
```

| Field | What it holds |
|---|---|
| `schema` | `1`. It changes when a field's meaning does: an engine refuses a version it wasn't built for |
| `file` | The path, as given |
| `sites` | The mutants, in the order they're read: by the caret's place, then operator and replacement |
| `skipped` | Only when the whole file is skipped: `{"code", "reason"}`, the code `apple-double`, `not-utf8`, `generated` or `unreadable`, the reason a sentence |
| `inactive` | Mutants not made because their code is in an `#if` branch this build doesn't compile |
| `unparsed` | Mutants not made because their declaration doesn't parse, or an operator near them is declared in another file, so its precedence, and the expression's shape, aren't known |

### A site

From the pricing sample, `if total >= 100 {`:

```json
{
  "operator": "mutastic/boundary",
  "line": 12, "column": 14,
  "start": 415, "end": 417, "original": ">=", "replacement": ">",
  "caret": {"start": 415, "end": 417},
  "arm": {"shape": "condition", "start": 409, "end": 421},
  "scope": {"kind": "function", "name": "Pricing.discount(total:)", "start": 360, "end": 470,
            "inlinable": false}
}
```

Every offset is a byte of the file as it is on disk, from 0, with `end` the byte after the last.

| Field | What it holds |
|---|---|
| `operator` | The operator's id, the other editions' where Swift has the same shape (below) |
| `line`, `column` | Where the caret starts, both from 1; the column counts characters, not bytes |
| `start`, `end` | The bytes the change replaces: empty for an `insert` |
| `original`, `replacement` | What those bytes hold, and what goes there instead |
| `caret` | The bytes to underline: the operator, for a change to one |
| `arm` | The code the switch chooses between: `shape`, `start`, `end` (below) |
| `scope` | The declaration whose body holds the site: `kind` (`function`, `initializer`, `deinitializer`, `accessor`, `subscript`), `name` (the types it's in and its own name, `Logger.handler.set`, stable for the mutant's id), its bytes, and `inlinable`. A stored property's or a global's value is a scope of its own, `variable`, named for its binding, `Courier.tries`; a default argument is in its declaration's, and an enum case's associated value's in the case's, `case`, `Attempt.again(times:)` |
| `closure` | Only in a closure: the innermost one's bytes, `{"start", "end"}` |
| `subject` | Only for an `insert`: the code it's about, `let user = session.user`, for the card |
| `arid` | Only for a mutant made but not run, the reason in the contract's words: `arid: only writes output`, `arid: only a failed check's message`, `arid: only checks a C call's result` |
| `equivalent` | Only for a mutant made but not run as it can't change what the code does, the reason in the contract's words: `equivalent: differs only when a is b. That can't happen because the if a != b around it rules it out.` |

### A function

A file's line has `functions` too: the signature of each function that holds a site, for the
recorder of its inputs and the test a card suggests (`build/sites.rs`'s `Signature`).

```json
{"name": "Pricing.discount(total:)", "base": "discount", "returns": "Int", "isStatic": false,
 "isPublic": true, "isHidden": false, "effects": [], "bodyOpen": 401, "inputs": ["total"],
 "parameters": [{"label": "total", "name": "total", "type": "Int", "hasDefault": false}],
 "owner": {"kind": "struct", "name": "Pricing",
           "initializers": [[{"label": "freeShippingFrom", "name": "freeShippingFrom",
                              "type": "Int", "hasDefault": true}]]}}
```

| Field | What it is |
|---|---|
| `name` | The scope's name, as each of its sites' `scope` gives it |
| `base` | Its own name, as a call writes it |
| `parameters` | Each as a call writes it: `label` (none for `_`), its `name` in the body, its `type` as written, `hasDefault` |
| `returns` | Its result type as written; none for `Void` |
| `isStatic`, `isPublic` | `static` or `class`; `public` or `open`, so code outside its module can call it with any input |
| `isHidden` | A test can't call it, even with `@testable import`: it, or a type or extension it's in, is `private` or `fileprivate` (an extension of a type the file declares so too), or a function's body or a closure holds it. No suggested test calls it |
| `effects` | `async`, `throws`: a call needs `await` or `try` |
| `isolation` | The actor its declaration says it runs on: `MainActor` or `nonisolated`, its own or its type's; left out when neither says. A suggested test of a `MainActor` function is on the main actor too |
| `owner` | The type it's declared in directly, `kind` and `name` (as a call writes it, `Outer.Inner` for a nested type), with each `initializers`' parameters: a struct's memberwise initializer when it declares none (a `let` with a value isn't a parameter, a `var` with one has a default). None for a function at the top level |
| `bodyOpen` | The byte after its body's `{` |
| `returnsAt` | Where its body's one expression starts, when the body gives it back without a `return` |
| `inputs` | The parameters a boundary card's fix may name as inputs (decision 78), by the name the body uses: each that isn't `inout`, and that the body neither assigns (`x = …`, `x += …`, `x.total = …`, `&x`) nor binds again (`var x = x`, `if let x`, a closure's `x in`) |

The field is new within schema 1: it adds, and changes no field's meaning.

### Declarations

`synsites --declarations` prints each file's functions instead, for the report, which shows each
test where it's written (`report/places.rs`):

```json
{"schema": 1, "file": "Tests/PricingTests/PricingTests.swift",
 "declarations": [{"name": "Shipping.isFree()", "line": 12, "column": 14}]}
```

- `name` is the function's name as a site's `scope` names it: the types it's in and its own name
  with its labels. A test's id in a run, `PricingTests.Shipping/isFree()`, is its module, then that
  name with `/` for `.`; an XCTest method's id has no labels, `PricingTests.PricingTests/testSmall`.
- `line` and `column` are where its name is written, both from 1, the column in characters.
- Every `#if` branch is read: a test in a branch the build leaves out never runs, so it's never
  looked for. A name a module declares twice isn't placed, since a run's name can't tell them
  apart.
- Only a SwiftPM package's test targets are read. An Xcode project's tests are left unplaced, under
  their module's name, as before.

### Writing the arms

Each mutant's arm is a whole statement, a local's value, or a condition, so no expression holds two
mutants and an error inside an arm names one. The engine writes them, in `build::write`, as follows:

1. **Group sites by arm,** its shape and bytes. Arms nest or stand apart, never overlap, so write
   them from the inside out.
2. **Write each arm's copies.** The original copy holds the arms inside it, written. Each changed
   copy is the arm's bytes with only its own change. Any arm inside the change is left out of that
   copy: two mutants are never live at once.
3. **Write the arm in its shape,** one copy per mutant, each behind the switch's number:

   | Shape | Written |
   |---|---|
   | `statement` | `if __mutastic.on(7) { S7 } else if __mutastic.on(8) { S8 } else { S }`, adding no line breaks: one inside a multi-line string's interpolation must be indented as the string is |
   | `initializer` | The same `if`, as the value: `let x = if __mutastic.on(7) { E7 } else { E }`, a local's, a stored property's or a global's |
   | `condition` | `(__mutastic.on(7) ? (C7) : (__mutastic.on(8) ? (C8) : (C)))`: the only ternary, and always a `Bool`, so the type checker has nothing to search. A default argument is one too, which can't be an `if`: its parameter's type types it. A call's argument that is a `Bool` by its operator (a comparison, `&&`, `||`, `!`), outside a macro, is one too, written in place: a statement arm would copy the whole call chain, a SwiftUI `body` of hundreds of lines, once per mutant |
   | `insert` | No arm: `replacement` is written at `start`, with `{n}` its switch's number. Inside another arm, it goes in that arm's original copy |

4. **Declare the runtime** in each module the build mutates, `@usableFromInline internal`, so that
   an `@inlinable` body (`scope.inlinable`) can call it:
   - `static func on(_ n: Int) -> Bool`, true while mutant `n` is live;
   - `static func none<T>(_ value: @autoclosure () throws -> T?) rethrows -> T? { nil }`, which a
     replacement calls for `nil` typed as `value` is, without working `value` out;
   - `static func seen(_ n: Int, _ values: @autoclosure () -> [(String, String)])`, a recorder's,
     writing each different call once, up to 4,096 lines, and `b` once a test has made 100,000
     calls, as the other editions' runtimes do.

### Suggested tests

A missed mutant's card writes the test to add, found as every edition finds one
(`mutastic_core::suggest`): by calling the function on candidate inputs as the code is and with the
mutant live, and keeping the first input where the two answer differently.

- **The call** (`build/call.rs`) is written from the site finder's signature: `Pricing().discount(total:
  100)`, on a value its initializer makes or on its type, with `try` as it needs. Only a function a
  test can call with whole numbers alone gets one.
- **The probe** (`build/probe.rs`) is a test written into the copy's test target, `@testable
  import` of the module, one for each function whose call is synchronous and gives back a whole
  number or a `Bool`. It does nothing unless `MUTASTIC_PROBE` names its candidates, and a run never
  lists it. One that doesn't compile costs only the suggestions: the probes are taken out and the
  copy built again.
- **The suggester** (`run/suggest.rs`) runs a missed mutant's probe twice through the test binary,
  once as the code is (calling each candidate twice, to leave out one that answers two ways) and
  once with the mutant live. A thrown error is `throws`; a trap ends the probe, and the mutant gets
  no suggestion rather than a wrong one.
- **An Xcode project's probes** (`run/xcode_parts.rs`) go at the end of the first file of each
  test target its scheme runs, as the runtime does, since a target that lists its files wouldn't
  build a file of its own; each imports the module its target builds (`PRODUCT_MODULE_NAME`). The
  run of every test finds them and keeps them out of the tests, and a missed mutant's probe runs
  with `test-without-building`, `-only-testing` and the probe's variables as `TEST_RUNNER_` ones. A
  probe there that doesn't compile costs the suggestions too: the file is put back as it was.

### Blame

A mutant that doesn't compile is withdrawn as unviable, with the compiler's message, by
`build::settle`. A compiler crash names none: settle bisects the live mutants of the declaration
the crash dump names (its line is the source's), half switched off a build, until one is left to
withdraw. That works when the error lands inside a changed copy, which names its mutant. So
the finder makes no site whose error, as far as syntax can tell, would land anywhere else:

- **Accessors are bodies, never arms.** A `get`, `set`, `_read` or `_modify` is mutated inside its
  body. Wrapping an accessor itself in an `if` turns the block into a getter, and every write to
  the property fails where it's written: the spike's `'handler' is a get-only property`.
- **Only what an `if` can hold is put in one.** Never a declaration, `defer`, `fallthrough`,
  `async let`, or a `guard` that binds or checks `#available`, whose effect reaches the code after
  it.
- **A first value is never removed:** a write to a local declared without one, or, in an
  initializer, to a property.
- **What a body gives back is never removed:** a closure's or a getter's only expression.
- **A call that may never return stays:** `fatalError`, `preconditionFailure`, `exit`, and any
  call ending a `guard`'s `else` or a block of a declaration that gives back a value, which
  compiles only because it never returns (a project's own `-> Never`, perhaps in another file).
  So does an initializer's `self.init` or `super.init`.
- **A closure's `return` isn't hidden.** A closure that doesn't write its type takes it from its
  `return`s, so a statement holding one (`guard c else { return nil }`) isn't put in an `if`: the
  closure would be typed otherwise, and its caller fail.
- **A replacement keeps its type.** `nil` is `__mutastic.none(x)`, and `a ?? b`'s default is
  `__mutastic.none(a) ?? b`, since a value alone in an `if` can be typed by itself (`[:]` as
  `[AnyHashable: Any]`) and fail where it's read.
- **No expression's shape is guessed:** an operator declared in another file leaves its expression
  unfolded, and its sites `unparsed`.

If an error still lands outside every changed copy, the sites' `closure` and `scope` say where to
look. Swift types a closure together with the call it's passed to, so a mutant that can't compile
inside one (`<` between two types that are only `Equatable`) can fail on that call instead:
withdraw, or bisect, the mutants whose `closure` holds the error, and failing that, whose `scope`
does. An error in a declaration with none names what
it's about (a property, a function), and the mutants whose `scope.name` starts with that name are
the ones to try.

### What gets no sites

- **What Swift works out when it compiles:** an enum case's raw value, an attribute's arguments,
  a value marked `@const` or `@section`, and a macro's arguments and default arguments, which the
  macro reads as syntax. A stored property's value, a global's and a default argument are worked
  out when they're read, so they're mutated as a body is: a stored or global value as a local's, a
  default argument in a ternary.
- **`#if` branches this build doesn't compile,** counted as `inactive`.
- **Whole files:** AppleDouble `._*` files, bytes that aren't UTF-8 (skipped, never a trap),
  generated files (`.pb.swift`, `.grpc.swift`, `.generated.swift`, and a header comment such as
  `// DO NOT EDIT` or SwiftGen's and Sourcery's `// Generated using`).

Calls that only write output (`print`, `debugPrint`, `dump`, `NSLog`, `os_log`, `DDLog…`, and a
log method on a logger: `logger.info`, `Self.log.error`), and the code in their arguments, are made
and marked `arid: only writes output`. A call of the project's own function that only writes
output, `logSaved(id)` where `logSaved` only prints, is `arid: only calls a function that only
writes output`, and the code in its arguments `arid: only feeds a function that only writes
output` (the contract's decision 42). The site finder reads every file it's given first, for
`OutputFunctions`: a function that gives back nothing, isn't `async`, `throws`, `mutating`,
`override`, `open` or `dynamic`, has no `inout` parameter and isn't in a protocol or an extension
that adds a conformance, whose body writes output and holds only output calls, calls of other such
functions, `let`s of plain values and `if`s on plain values around those; every function by its
name must qualify, and a function that calls itself never does. The call is a statement, by the
function's name or on `self`, `Self` or a type's name, and every value it's given is plain: no
call, store, closure, `try` or `await`. The message of `assert`, `precondition`, `assertionFailure`,
`preconditionFailure` and `fatalError` is `arid: only a failed check's message`.

A check of a C call's result is `arid: only checks a C call's result`, its condition and the check
itself: `precondition(err == 0, …)` after `let err = pthread_mutex_init(…)`, which no test can make
fail. Without types, a C call is told by its shape, and the rule misses one rather than call Swift
logic arid: a free function, not a method, named in lower case with an underscore
(`pthread_mutex_init`, `clock_gettime`), as Swift's names never are, or one of a few POSIX names
without one (`open`, `close`, `fcntl`, `kevent`); compared with a constant (a whole number, or a
name in capitals, `EINTR`), directly or through a name the nearest earlier statement of its block
sets to the call; in `precondition` or `assert`, or a `guard` whose `else` only fails.

### The operators

The ids are the other editions', where Swift has the shape. Which ones a run uses is the engine's
choice: the finder makes them all.

| Id | Change |
|---|---|
| `mutastic/boundary` | `<` and `<=`, `>` and `>=` |
| `mutastic/remove-conditional` | A condition always holds, and never does; an optional binding (`if let`, `guard let`, `while let`) never binds, an `insert` of `, !__mutastic.on({n})` |
| `mutastic/logical-connector` | `&&` and `\|\|` |
| `mutastic/comparison` | The comparison that agrees at the edge: `<` to `!=`, `==` to `<=` and `>=` |
| `mutastic/other-comparison` | Each other comparison; a condition reversed, `c` and `!c` |
| `mutastic/math` | `+` and `-`, `*` and `/`, `&+` and `&-`, and their `=` forms |
| `mutastic/other-arithmetic` | Each other of `+ - * / %`; no `%` on a floating-point side |
| `mutastic/remove-negation` | `-x` to `x` |
| `mutastic/bitwise` | `&`, `\|` and `^` to each other |
| `mutastic/return-value` | A returned value to another of the declared type: `0` (`1` for `0`), the other `Bool`, `""`, `nil`, `[]`, `[:]` |
| `mutastic/unwrap-try` | `try` to `try!` |
| `mutastic/remove-void-call` | A call statement removed |
| `mutastic/remove-discarded-call` | `_ = f()` removed |
| `mutastic/remove-assignment` | `x = v` to `_ = v`, for a local |
| `mutastic/remove-field-write` | The same for a property or a subscript |
| `mutastic/boolean-constant` | A `true` or `false` argument turned over |
| `library/swap-string` | `hasPrefix` and `hasSuffix`, `uppercased` and `lowercased` |
| `library/swap-math` | `min` and `max`, `floor` and `ceil` |
| `library/swap-ends` | `first` and `last`, `removeFirst`, `popFirst`, `dropFirst` and `prefix` and their other ends |
| `library/swap-index-of` | `firstIndex` and `lastIndex` |
| `stream/swap-match` | `contains(where:)` and `allSatisfy` |
| `stream/remove-stage` | `filter`, `sorted`, `reversed`, `dropFirst`, `dropLast`, `prefix` or `suffix` left out of a chain that goes on, or of a loop's sequence |
| `optional/no-default` | `a ?? b` to `a!` |
| `optional/always-default` | `a ?? b` to `__mutastic.none(a) ?? b` |
| `swift/remove-guard` | A `guard` that binds nothing, removed |
| `swift/try-nil` | `try? f()` to `nil`, as if `f()` had thrown |
| `swift/chain-nil` | An optional chain, `a?.b.c`, to `nil`, as if a link were missing |
