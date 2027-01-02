# Troubleshooting

When a run stops, it says why in one sentence, where it looked, and the command to run next, on
stderr, with exit code 2 (3 when the tests themselves fail). This page is the cases you're most
likely to meet first, and what to do about each.

## Ask mutastic doctor

When you don't know where to start, `mutastic doctor` looks at how a project is set up and at what
its last run said of its tests, and says what to fix, with the command that does it. This is the
pricing sample after a run held to a threshold above its score:

```sh
mutastic doctor samples/pricing
```

<!-- output: troubleshooting/doctor -->
```text
 ! Your tests run this code but miss 1 of the 11 changes made to it  weak-tests
     Pricing.swift     1 of   11 missed  ━━━━━━━━━━━━━━━━━━━━━━──
     fix  mutastic next samples/pricing   the one most worth a test, and the test to write

      From  the run on 1 January, today
    Doctor   PASS  1 to improve · 10 fine
```

It only reads files. It builds nothing, runs no test and changes nothing, so it's quick and safe to
run anywhere. What it can find, by the name each finding ends its first line with:

| Check | What it finds |
|---|---|
| `config-unreadable` | `mutastic.yaml` has a mistake, so every run stops |
| `records-unreadable` | The ignores or proposals in `.mutastic` have a mistake, so every run stops |
| `no-run` | There's no full run on record, so nothing is known of the tests |
| `weak-tests` | Tests run the code and don't notice it change: coverage is high and the score isn't |
| `untested-code` | No test reaches the code at all |
| `slow-tests` | A few tests take most of the tests' time: see [A few slow tests](#a-few-slow-tests) |
| `long-run` | A full run takes ten minutes or more: see [A full run that takes too long](#a-full-run-that-takes-too-long) |
| `baseline-caught` | The baseline lists misses your tests catch now, so losing those tests wouldn't count as new |
| `proposals-waiting` | An agent proposed an ignore, and a person has to accept or withdraw it |
| `agent-notes-old` | The notes `mutastic init --agents` wrote are an older version's |
| `agent-notes-unread` | The notes are in `AGENTS.md`, and `CLAUDE.md` doesn't read it |

The first two are broken, and doctor exits with 1 for them. The rest are to improve: doctor says
them and exits with 0, so its advice never fails a build. `weak-tests` and `untested-code` show only
when the last run is below its threshold, as a run that reaches it is as good as you asked for.

Doctor still names each check it skipped, with the reason, when one doesn't suit a project and its
`mutastic.yaml` leaves it out. A check that finds something broken can't be skipped:

```yaml
doctor:
  - skip: untested-code
    reason: the importer goes in March
```

### A few slow tests

mutastic tries each mutant against the tests that reach it, so you pay for a slow test again and
again. `slow-tests` names the tests that take a second or more, and ten times as long as most of the
others, when together they take half of the tests' time.

Make them faster if you can: look for a sleep, a server started for one test, or a large file read
each time. If a test has to be slow, leave it out of the runs you wait for, and keep it in the full
one:

```sh
mutastic run --since=origin/main --exclude-tests='StatementTests.statementIsWhole()'
```

A mutant that only that test catches then shows as missed, so go by the full run.

### A full run that takes too long

`long-run` shows when a full run takes ten minutes or more. On each pull request, run only the
mutants on changed lines, with `mutastic run --since=origin/main`, and give the full run a schedule:

| A full run takes | When to run it |
|---|---|
| Under ten minutes | On each merge to main |
| Ten minutes to an hour | Every night |
| Over an hour | Once a week or before a release, [split across CI jobs](reference/commands.md#--shard) |

Keep the full run somewhere. A run of changed lines can't see that a change to a test stopped it
catching mutants elsewhere.

## No Swift project there

mutastic runs on the directory it's given, or the one it's run in, and that directory, or one
above it, needs a `Package.swift`, an `.xcodeproj` or an `.xcworkspace`. From inside a package,
`mutastic run Sources/Pricing` runs the package, as `swift build` would build it:

```sh
mutastic run nowhere
```

<!-- output: troubleshooting/no-project -->
```text
mutastic: there's no project in nowhere for mutastic to test.
It looked in /home/you/project/nowhere and every directory above it, for a Package.swift, an .xcodeproj or an .xcworkspace.
Go to your project, or name its directory:
  mutastic run <project directory>
```

Name the package's directory, the one with its `Package.swift`, or `cd` into it.

## A mistyped command

A word that's nearly a command gets the command it was close to:

```sh
mutastic verfiy m86f9a31d samples/pricing
```

<!-- output: troubleshooting/mistyped -->
```text
mutastic: mutastic has no command verfiy. There's one called verify.
  mutastic verify m86f9a31d samples/pricing
```

## The tests fail without any mutant

Before any mutant runs, every test runs with no mutant in. A test that fails there would seem to
catch every mutant it reaches, so the run stops and names it. Here a test that expects free
shipping below the threshold was added to the pricing sample:

<!-- added to: samples/pricing/Tests/PricingTests/PricingTests.swift -->
```swift
@Test func shippingIsFreeAtFortyNine() {
  #expect(Pricing().shipping(total: 49) == 0)
}
```

```sh
mutastic run samples/pricing
```

<!-- output: troubleshooting/red -->
```text
mutastic: PricingTests.shippingIsFreeAtFortyNine() fails without any mutant, so mutastic can't judge one.
It failed: Expectation failed: (Pricing().shipping(total: 49) → 5) == 0
To run without it until it's fixed, list it under exclude-tests: in mutastic.yaml with a reason, or for this run add --exclude-tests='PricingTests.shippingIsFreeAtFortyNine()'
Its output is in samples/pricing/.build/mutastic/tests.log. To run it alone:
  swift test --package-path samples/pricing --filter 'PricingTests\.shippingIsFreeAtFortyNine\(\)'
```

The run exits with 3. Fix the test, or the code, until `swift test` passes; the tests' own output
is in `.build/mutastic/tests.log`. A test that can't pass here, one that needs a server or a fixed
port, can be left out of every run with `exclude-tests:` in `mutastic.yaml`, or of one run with
`--exclude-tests` (see [Running on your project](running.md#tests-that-cant-run-here)).

## A mutant that doesn't compile

Some changes don't compile in every place they're made: a `+` on two strings has no `-`, say.
mutastic finds the mutant the compiler's error is in, withdraws it, and builds again; the progress
line says how many were withdrawn, and the summary's `Build` line how many rounds it took. A
withdrawn mutant isn't counted, for or against your tests. See
[How the tests are run](concepts/test-runs.md#one-build-for-every-mutant).

## A run that takes long

Most of a run's time is the build, the coverage pass and the mutants' tests. To spend less:

- `--since=main` runs only the mutants on lines changed since `main`, and `--at` the ones on the
  lines you name.
- `--shard=1/4` runs one share of the mutants, for splitting a run across CI jobs, and
  `--from-shards` puts the shares back together.
- `--exclude-tests` leaves out a slow test that can't catch anything.

An Xcode project takes longer than a package: see [Xcode projects](concepts/xcode.md).

## Xcode projects

A project with several schemes, an Xcode that's older than the one that saved the project, or
tests for a platform mutastic doesn't run on each stop with their own code:
[Xcode projects](concepts/xcode.md#when-it-stops) has them.
