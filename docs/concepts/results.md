# Results and the score

A **mutant** is your code with one small change in it, `>=` becoming `>` say. mutastic runs the
tests that reach the change. If one fails, the tests noticed: the mutant is **caught**. If they all
pass, nothing checks what that code does: the mutant is **missed**, and that's a gap in the tests.

## What happens to a mutant

| Result | Symbol | Means |
|---|---|---|
| Caught | ✓ | A test failed with the mutant in. |
| Missed | ✗ | Every test that reaches it still passes: a gap in the tests. |
| Timed out | ⏱ | The tests stopped finishing in time, usually a loop that no longer ends. Counts as caught. |
| Not covered | ○ | No test reaches it. |
| Skipped | | Never run, for the reason given with it. Left out of the score. |

## What each one looks like

A **missed** mutant gets a card: the line with the change marked, and what the tests did there.
This is the pricing sample's, in the brief format:

```sh
mutastic run --format=brief samples/pricing
```

<!-- output: concepts/format-brief -->
```text

 Missed ────────────────────────────────────────────────────────────

 ❯ Sources/Pricing/Pricing.swift  1 missed in 1 function

  ✗ MISSED  no test checks discount() at total == 100
    ┌─ Sources/Pricing/Pricing.swift:12
    │
 12 │     if total >= 100 {
    │              ^^ >= changed to >
    │
    = note: every test calls discount() away from the boundary
            inputs seen: 50, 250 (none is 100)
    = id: m86f9a31d · mutastic run --only=m86f9a31d samples/pricing --format=full for the whole card

 hint: mutastic explain m86f9a31d samples/pricing   (why no test catches it; then mutastic verify m86f9a31d samples/pricing once one does)

     Files  0 clean | 1 with misses
   Mutants  ✓ 10 caught · ✗ 1 missed (11)
  Worst at  Pricing.discount() 1 ✗
     Build  one build of every mutant, 1 round (build)
 Test runs  14 (33 without coverage selection)
  Start at  04:08:24
  Duration  22.0s (setup 407ms, build 21.1s, coverage 46ms, mutants 252ms, checking 44ms, reports 73ms)
     Tests  3 on swift 6.3.3 · 4 workers
   Reports  samples/pricing/.build/mutastic/mutation.json · samples/pricing/.build/mutastic/mutation.html
     Score  90.9%   PASS  1 missed, above the threshold of 80.
```

A **caught** one names the test that caught it, as `verify` says:

<!-- output: getting-started/verify -->
```text
mutastic: m86f9a31d is caught by PricingTests.discountAtTheTotalEdge()
```

A **timed-out** one changed a loop so that it never ends. Here the pricing sample counts a van's
trips, and `left -= load` made `left += load` keeps the loop going until the time is up:

<!-- added to: samples/pricing/Sources/Pricing/Pricing.swift -->
```swift
extension Pricing {
  /// How many trips a van makes to carry `weight`, `load` at a time.
  public func trips(weight: Int, load: Int) -> Int {
    var left = weight
    var count = 0
    while left > 0 {
      left -= load
      count += 1
    }
    return count
  }
}
```

<!-- added to: samples/pricing/Tests/PricingTests/PricingTests.swift -->
```swift
@Test func aVanCarriesALoadEachTrip() {
  #expect(Pricing().trips(weight: 25, load: 10) == 3)
}
```

```sh
mutastic verify m20f6d56e samples/pricing
```

<!-- output: concepts/timed-out -->
```text
mutastic: m20f6d56e is caught by a timeout
```

Code **no test reaches** is listed once per function, with its lines and how many mutants are on
them, and an assertion to start its test with where mutastic finds one: see
[Suggested tests](suggested-tests.md).

A **skipped** one is never run, and says why, its kind first, as `explain` shows: see
[Skipped mutants](#skipped-mutants).

## How a test catches a mutant

A test catches a mutant by failing, the way it would fail in your own test run: an `#expect` or an
`XCTAssert` that doesn't hold, an error the test doesn't expect, a `#require` that stops it. A
mutant that traps, by a failed `precondition`, an overflow or a force unwrap of `nil`, is caught by
the test that ran into it: the trap ends the test process, and mutastic runs each test it left
unfinished again on its own to find which one crashes. See
[How the tests are run](test-runs.md#a-crash-ends-the-whole-process).

## Which tests reach a line

Before any mutant, mutastic runs every test once with coverage on and records the lines each one
runs. A mutant then runs against only the tests that reach its line, and a mutant no test reaches
is not covered, with no tests run. Swift Testing's tests and XCTest's are both recorded, each test
on its own. See [How the tests are run](test-runs.md#only-the-tests-that-reach-it).

## The score

The score is the share of the mutants that ran which the tests noticed:

```text
score = (caught + timed out) / (every mutant − skipped) × 100
```

A mutant no test reaches counts against the score, as one no test checks does. A run passes when
the score reaches the threshold, which `--threshold` sets; a run with nothing to score says so,
rather than claiming 100%.

## When a catch isn't the mutant's

A catch only counts if the mutant made the test fail. So once every mutant has its result, each
test that caught one runs again, once, on your code as it is, with no mutant in: on its own, after
the mutants. A test that fails there didn't need a mutant to fail: it likely depends on something
another test leaves behind. Its catches don't count, it's left out, and each mutant it reached runs
again without it. The run doesn't pass while such a test is there, whatever the score, and exits
with status 3: see [Troubleshooting](../troubleshooting.md#the-tests-fail-without-any-mutant).

A mutant can also leave a file behind that makes a good test fail: a message never taken out of a
queue, say, in a file the tests keep in the directory they run in, or a data file emptied. So a test
that fails on its own runs again without the files the run's tests made or changed:

1. In a clean copy of that directory, which leaves those files out.
2. If it fails there too, in mutastic's copy of your package, with those files put back as your
   package has them. A test that reads a data file by its whole path, from `#filePath`, needs this.

If it passes either time:

- the run names it `! left files: … without outbox.txt …` instead of flaky, and doesn't fail for it;
- `run-finished` and `mutation.json` list it in `leftFiles`, with the files, what it failed with and
  the mutants run again;
- its catches still don't count, as it failed with or without a mutant. To have them count, reset
  the file before the test runs, not only after.

This is for Swift packages. Xcode runs a project's tests in a directory it picks, which mutastic
can't copy, so there such a test still counts as one that fails on its own.

## Skipped mutants

Some changes would tell you nothing, so mutastic doesn't run them. Each skip says why, with a kind
first, and the summary counts them by kind (`2 skipped (1 arid, 1 unviable)`):

| Kind | Means | For example |
|---|---|---|
| `unviable:` | It doesn't compile, and the build withdrew it | `unviable:` and the compiler's error |
| `arid:` | Code a test could check, but none should have to ([why](../arid.md)) | `arid: only writes output`, for a `print` or a logger's call removed; `arid: only a failed check's message`; `arid: only checks a C call's result`; `arid: only sizes a collection's first allocation`, for `reserveCapacity`; `arid: only calls a function that only writes output`, and `arid: only feeds` one |
| `equivalent:` | No test can tell it from the code | A boundary its guard rules out (`distance > 0` made `distance >= 0` after `guard distance != 0`); a boundary where both sides give the same value at the edge (`if x > largest { largest = x }`, `a < b ? a : b`); a boundary the test before it already decides (`a > 2` made `a >= 2` in `a > 0 \|\| a > 2`); a comparison of a `UInt` with 0 changed only where it would be below 0 (`n == 0` made `n <= 0`) |
| `user:` | The project's own decision, in `mutastic.yaml` or `.mutastic/ignores.yaml` | ``user: written by a code generator (rule `skip: …`)`` |
| `twin:` | It always does what another mutant at its place does, and that one runs for it ([Twins](#twins)) | `twin: same as m911a2864` |

A mutant is unviable when the build withdrew it, and its reason is the compiler's error. A change
that doesn't compile is one no test needs to catch, so it's left out of the score. See
[How the tests are run](test-runs.md#one-build-for-every-mutant).

Code mutastic doesn't make mutants for at all, such as test code and code in an `#if` branch the
build doesn't compile, isn't in the count.

### Twins

Two mutants at one place can always do the same. Running both would cost a second run and count
one gap twice. So only one of them runs, and the other is skipped as `twin: same as <id>`, naming
the one that runs. Its result is that one's, and the place counts once in the score.

- **The same code.** A function that returns `total >= 100` gets `return true` from
  `mutastic/return-value` and the condition made `true` from `mutastic/remove-conditional`. It's
  one change, made twice.

A twin keeps its id, and the id keeps working: `verify`, `run --only` and `explain` run the one
it's the same as, and say so.
