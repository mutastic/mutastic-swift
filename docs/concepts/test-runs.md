# How the tests are run

A mutation tool is only as good as its verdicts: a mutant marked caught when no test noticed it
hides a gap, and one marked missed when a test did costs you time. This page is what the Swift
edition does to keep each verdict true, and what you'll see when it can't. What a run says as it
goes, on the pricing sample:

```sh
mutastic run samples/pricing
```

<!-- output: concepts/run-progress -->
```text
mutastic 1.5.5 · reading the Swift project…
building  11 mutants in one build · 4 workers
built     11 mutants in 7.9s · 1 round (build), none withdrawn
coverage  3 tests on swift 6.3.3 in 25ms · 11 mutants
 ❯  pricing  Sources/Pricing/Pricing.swift (11 mutants | 1 missed) 144ms
   × discount() :12 >= becomes >
ran       11 mutants in 156ms · ✓ 10 caught · ✗ 1 missed · ○ 0 not covered · ⏱ 0 timed out
checked   1 missed mutant in 25ms · a test to write for 1
```

Each phase says when it ends. While one runs, a terminal shows a block under these lines, and a
log gets a line whenever 30 seconds pass without one: see
[While it runs](../running.md#while-it-runs).

## One build for every mutant

Building a Swift project takes long enough that one build per mutant would take all day. So
mutastic copies your project into `.build/mutastic`, writes every mutant into the copy at once,
each behind a switch, and builds the copy once. Each mutant's tests then run with its switch on,
in a process of their own. Your own sources are never touched.

In the copy, a condition with mutants becomes a chain of `?:`, one switch for each mutant,
`__mutastic.on(3)`, with your code last, and a statement with mutants an `if`, `else if`, `else`
chain the same way. A small file of mutastic's own, `__mutastic.swift`, holds the switch, which
reads `MUTASTIC_ACTIVE` once, as the test process starts: with no mutant named, every switch is
off, so the copy behaves as your code does. Nothing in the copy adds a line, so a crash's line and
a card's line are your file's. A file is written into the copy only when its bytes change, and one
you delete or rename is taken out of it, so the next run's build is incremental.

A mutant that doesn't compile is found by the build: mutastic finds which one the compiler's error
is in, withdraws it with the compiler's reason, and builds again, for as many rounds as it takes.
A withdrawn mutant isn't counted for or against your tests. The summary's `Build` line says how
many rounds there were, and the progress says how many were withdrawn.

## Only the tests that reach it

Before any mutant runs, every test runs once with coverage on, to see which lines each reaches.
Each mutant then runs only against the tests that reach its line, and a mutant no test reaches is
`not covered`, with no tests run. The summary's `Test runs` line shows the runs this saved. Each
test runs on its own in that pass, so a test that only passes after another has run stops the run
there, before any mutant.

## When there's nothing to run

A run of a change that touched no mutant's line, of skipped mutants only, or of a share that holds
none has nothing to measure. So mutastic builds nothing and runs no test: it finds the mutants,
lists the skipped ones with their reasons, and passes with nothing to measure. On a clean tree:

```sh
mutastic run samples/pricing --since=HEAD
```

<!-- output: concepts/nothing-to-run -->
```text

    Files  0 clean
  Mutants  ✓ 0 caught (0)
  Changed  0 lines in 0 files since HEAD
    Build  nothing built: no mutant to run
 Start at  22:28:55
 Duration  23ms (setup 23ms)
    Tests  none ran: no mutant to run
    Score  none   PASS  Nothing to measure: no mutants to score.
```

`--force-coverage` builds the copy and runs the tests anyway, to check that they pass or to time
them.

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

That run gives a test 5 minutes at most. One stopped there runs again, and if it then passes it's
left out and named for what it is: `! too slow: … was stopped after 5m00s, the most a test gets,
then passed in 4m30s when run again`. It isn't flaky, so there's nothing random to look for: make it
faster or split it in two, and it counts.

## Tests that depend on their order

Swift Testing runs a target's tests side by side in one process, in an order that changes from
run to run. A test that only fails after another has left some global state behind would then
seem to catch mutants it doesn't. So before the mutants run, mutastic runs the tests one at a time
in the order they're declared, with no mutant in. When some fail there, the run says so in a
`note` after the coverage line, naming them, and a catch by one of those tests counts only if the
test fails on its own with the mutant in too. Its other catches stand.

## Compared with the last run

Each full run keeps what it found in `.build/mutastic/last-run.tsv`, and the next full run compares
with it: the score line says what changed in between, `same code`, `code changed` or `mutastic
changed`, beside the change in score (`= vs last run`). With the code, the tests and mutastic
unchanged, a mutant whose result changed names the test that caught it as `! likely flaky: …`.
Only a full run compares and records: a run of one mutant (`--only`, `verify`, `explain`) says
nothing about the others, and a run of a change (`--since`) has a different score by design.

## One run across CI jobs

`--shard=N/M` runs only the Nth of M shares of the mutants, and `--from-shards=DIR` puts the shares
back together as the whole run. Each share still makes its own build and runs every test in the
coverage pass, so a mutant's result is the one a whole run would give it: see
[Running in CI](../ci.md).
