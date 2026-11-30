# How the tests are run

A mutation tool is only as good as its verdicts: a mutant marked caught when no test noticed it
hides a gap, and one marked missed when a test did costs you time. This page is what the Swift
edition does to keep each verdict true, and what you'll see when it can't.

## One build for every mutant

Building a Swift project takes long enough that one build per mutant would take all day. So
mutastic copies your project into `.build/mutastic`, writes every mutant into the copy at once,
each behind a switch, and builds the copy once. Each mutant's tests then run with its switch on,
in a process of their own. Your own sources are never touched.

A mutant that doesn't compile is found by the build: mutastic finds which one the compiler's error
is in, withdraws it with the compiler's reason, and builds again, for as many rounds as it takes.
A withdrawn mutant isn't counted for or against your tests. The summary's `Build` line says how
many rounds there were, and the progress says how many were withdrawn.

## Only the tests that reach it

Before any mutant runs, every test runs once with coverage on, to see which lines each reaches.
Each mutant then runs only against the tests that reach its line, and a mutant no test reaches is
`not covered`, with no tests run. The summary's `Test runs` line shows the runs this saved.

## Swift Testing and XCTest

Both run, alone or together in one test target. In a SwiftPM package, mutastic runs the test
binary directly, without `swift test`'s start-up: it reads Swift Testing's event stream for its
tests, and XCTest's own output for XCTest's, which never reach that stream. On macOS the test
bundle is loaded the way `swift test` loads it there. An Xcode project's tests run through
`xcodebuild`: see [Xcode projects](xcode.md).

## A crash ends the whole process

Every mutant of a test target is in one binary, so a mutant that crashes, by a trap or a force
unwrap of `nil`, takes the test process down with every test still in it. When that happens,
mutastic runs each test the crash left unfinished again on its own, and the one that crashes alone
is the one that caught the mutant. A run in which no test started is never a catch, and a run
that ran no tests is never a miss.

## Time limits

Without any mutant in, every test runs first, and that run sets each mutant's time limit from how
long its tests took. A mutant whose tests run past it is `timed out`. mutastic stops them with
`SIGKILL`: see [Time limits](../running.md#time-limits) for why a script of yours should too.

The same first run checks your tests pass with no mutant in: a test that fails there can't tell
you anything about a mutant, so the run stops and names it. See
[Troubleshooting](../troubleshooting.md#the-tests-fail-without-any-mutant).

## Tests that depend on their order

Swift Testing runs a target's tests side by side in one process, in an order that changes from
run to run. A test that only fails after another has left some global state behind would then
seem to catch mutants it doesn't. So before the mutants run, mutastic runs the tests one at a time
in the order they're declared, with no mutant in. When some fail there, the run says so in a
`note` after the coverage line, naming them, and a catch by one of those tests counts only if the
test fails on its own with the mutant in too. Its other catches stand.
