# Working test-first: the refactor

Two more cycles on the rule [Working test-first](test-first.md) started, each adding a tier, until
the code says the same thing three times. Then the refactor, done: mutastic on the cycle's lines
first, the change with the suite green, and mutastic on the lines it changed.
[Working test-first](https://docs.mutastic.io/concepts/test-first/), under Concepts on the docs
site, says why mutastic comes where it does.

The spec, a tier at a time: loyal customers get 5 off orders of 30 or more, 10 off orders of 100 or
more, and 20 off orders of 250 or more.

## Before you start

Start where [Working test-first](test-first.md) ends: `loyaltyCredit(total:)` in
`samples/pricing`, with its three tests, and that cycle committed. Each cycle here ends with a
commit too: `--since=HEAD` runs the mutants on the lines changed since the last one.

## 10 off from 100

A test for the new tier, at the end of `PricingTests.swift`:

<!-- added to: samples/pricing/Tests/PricingTests/PricingTests.swift -->
```swift
// 10 off orders of 100 or more.
@Test func loyalCustomersGetTenOffFrom100() {
  #expect(Pricing().loyaltyCredit(total: 150) == 10)
}
```

It fails, as it should: the code gives 5.

```sh
mutastic run samples/pricing
```

<!-- output: test-first-refactor/red-100 -->
```text
mutastic: PricingTests.loyalCustomersGetTenOffFrom100() fails without any mutant, so mutastic can't judge one.
It failed: Expectation failed: (Pricing().loyaltyCredit(total: 150) → 5) == 10
To run without it until it's fixed, list it under exclude-tests: in mutastic.yaml with a reason, or for this run add --exclude-tests='PricingTests.loyalCustomersGetTenOffFrom100()'
Its output is in samples/pricing/.build/mutastic/tests.log. To run it alone:
  swift test --package-path samples/pricing --filter 'PricingTests\.loyalCustomersGetTenOffFrom100\(\)'
```

The least code that passes is a second `if`, above the first, as the higher tier wins. In place of
`loyaltyCredit`:

<!-- changed in: samples/pricing/Sources/Pricing/Pricing.swift -->
```swift
/// For loyal customers: 5 off orders of 30 or more, and 10 off from 100.
public func loyaltyCredit(total: Int) -> Int {
  if total >= 100 {
    return 10
  }
  if total >= 30 {
    return 5
  }
  return 0
}
```

The whole suite passes. mutastic on the cycle's lines:

```sh
mutastic run samples/pricing --since=HEAD
```

<!-- output: test-first-refactor/run-100 -->
```text

 Missed ────────────────────────────────────────────────────────────

 ❯ Sources/Pricing/Pricing.swift  1 missed in 1 function

  ✗ MISSED  no test checks loyaltyCredit() at total == 100
    ┌─ Sources/Pricing/Pricing.swift:28
    │
 27 │   public func loyaltyCredit(total: Int) -> Int {
 28 │     if total >= 100 {
    │              ^^ >= changed to >
 29 │       return 10
    │
    = mutant  - if total >= 100 {
              + if total > 100 {
    = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary
    = note: every test calls loyaltyCredit() away from the boundary
            inputs seen: 29, 30, 50, 150 (none is 100)
            covered by PricingTests.loyalCustomersGetFiveOff(), PricingTests.loyalCustomersGetTenOffFrom100(), PricingTests.loyaltyCreditAtTheTotalEdge() and 1 more (all 4 covering tests still pass)
    = help: test loyaltyCredit() with total = 100 and assert the result

            // in Tests/PricingTests/PricingTests.swift
            @Test func loyaltyCreditAtTheTotalEdge2() {
              #expect(Pricing().loyaltyCredit(total: 100) == 10) // today 10 · with this mutant 5
            }
            check today's value is the one you intend: the test pins what the code does now

    done when  mutastic verify m8a0288b4 samples/pricing passes
    reproduce  mutastic run --only=m8a0288b4 samples/pricing
    or ignore  mutastic ignore m8a0288b4 --reason="<why>" samples/pricing

 hint: mutastic explain m8a0288b4 samples/pricing   (why no test catches it; then mutastic verify m8a0288b4 samples/pricing once one does)

     Files  0 clean | 1 with misses
   Mutants  ✓ 3 caught · ✗ 1 missed (4)
   Changed  4 lines in 1 file since HEAD
  Worst at  Pricing.loyaltyCredit() 1 ✗
     Build  one build of every mutant, 1 round (build)
 Test runs  13 (28 without coverage selection)
  Start at  04:10:00
  Duration  1.7s (setup 101ms, build 1.3s, coverage 74ms, mutants 135ms, checking 35ms, reports 33ms)
     Tests  7 on swift 6.3.3 · 4 workers
   Reports  samples/pricing/.build/mutastic/mutation.json · samples/pricing/.build/mutastic/mutation.html
     Score  75.0%   FAIL  Below the threshold of 80: 1 missed, 0 not covered.
```

The new test is at 150, so nothing checks the edge at 100. The new lines' other mutants are caught
by the tests there are: the one at 50 wants 5, not 10, and the new one wants 10, not 5 or 0.

The card's test, with its value checked against the spec: an order of exactly 100 gets 10 off. The
card calls it `loyaltyCreditAtTheTotalEdge2`, as the edge at 30 has the first name, so name it for
its edge:

<!-- added to: samples/pricing/Tests/PricingTests/PricingTests.swift -->
```swift
@Test func loyaltyCreditAtThe100Edge() {
  #expect(Pricing().loyaltyCredit(total: 100) == 10)
}
```

```sh
mutastic verify m8a0288b4 samples/pricing
```

<!-- output: test-first-refactor/verify-100 -->
```text
mutastic: m8a0288b4 is caught by PricingTests.loyaltyCreditAtThe100Edge()
```

Two `if`s are not yet a pattern, so there's nothing to refactor. Commit.

## 20 off from 250

The same cycle, a tier up. The test:

<!-- added to: samples/pricing/Tests/PricingTests/PricingTests.swift -->
```swift
// 20 off orders of 250 or more.
@Test func loyalCustomersGetTwentyOffFrom250() {
  #expect(Pricing().loyaltyCredit(total: 300) == 20)
}
```

```sh
mutastic run samples/pricing
```

<!-- output: test-first-refactor/red-250 -->
```text
mutastic: PricingTests.loyalCustomersGetTwentyOffFrom250() fails without any mutant, so mutastic can't judge one.
It failed: Expectation failed: (Pricing().loyaltyCredit(total: 300) → 10) == 20
To run without it until it's fixed, list it under exclude-tests: in mutastic.yaml with a reason, or for this run add --exclude-tests='PricingTests.loyalCustomersGetTwentyOffFrom250()'
Its output is in samples/pricing/.build/mutastic/tests.log. To run it alone:
  swift test --package-path samples/pricing --filter 'PricingTests\.loyalCustomersGetTwentyOffFrom250\(\)'
```

A third `if`, above the others:

<!-- changed in: samples/pricing/Sources/Pricing/Pricing.swift -->
```swift
/// For loyal customers: 5 off orders of 30 or more, 10 off from 100, and 20 off from 250.
public func loyaltyCredit(total: Int) -> Int {
  if total >= 250 {
    return 20
  }
  if total >= 100 {
    return 10
  }
  if total >= 30 {
    return 5
  }
  return 0
}
```

```sh
mutastic run samples/pricing --since=HEAD
```

<!-- output: test-first-refactor/run-250 -->
```text

 Missed ────────────────────────────────────────────────────────────

 ❯ Sources/Pricing/Pricing.swift  1 missed in 1 function

  ✗ MISSED  no test checks loyaltyCredit() at total == 250
    ┌─ Sources/Pricing/Pricing.swift:28
    │
 27 │   public func loyaltyCredit(total: Int) -> Int {
 28 │     if total >= 250 {
    │              ^^ >= changed to >
 29 │       return 20
    │
    = mutant  - if total >= 250 {
              + if total > 250 {
    = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary
    = note: every test calls loyaltyCredit() away from the boundary
            inputs seen: 29, 30, 50, 100, 150, 300 (none is 250)
            covered by PricingTests.loyalCustomersGetFiveOff(), PricingTests.loyalCustomersGetTenOffFrom100(), PricingTests.loyalCustomersGetTwentyOffFrom250() and 3 more (all 6 covering tests still pass)
    = help: test loyaltyCredit() with total = 250 and assert the result

            // in Tests/PricingTests/PricingTests.swift
            @Test func loyaltyCreditAtTheTotalEdge2() {
              #expect(Pricing().loyaltyCredit(total: 250) == 20) // today 20 · with this mutant 10
            }
            check today's value is the one you intend: the test pins what the code does now

    done when  mutastic verify m8a0288b4 samples/pricing passes
    reproduce  mutastic run --only=m8a0288b4 samples/pricing
    or ignore  mutastic ignore m8a0288b4 --reason="<why>" samples/pricing

 hint: mutastic explain m8a0288b4 samples/pricing   (why no test catches it; then mutastic verify m8a0288b4 samples/pricing once one does)

     Files  0 clean | 1 with misses
   Mutants  ✓ 3 caught · ✗ 1 missed (4)
   Changed  4 lines in 1 file since HEAD
  Worst at  Pricing.loyaltyCredit() 1 ✗
     Build  one build of every mutant, 1 round (build)
 Test runs  19 (36 without coverage selection)
  Start at  04:10:12
  Duration  2.5s (setup 137ms, build 1.9s, coverage 132ms, mutants 171ms, checking 45ms, reports 49ms)
     Tests  9 on swift 6.3.3 · 4 workers
   Reports  samples/pricing/.build/mutastic/mutation.json · samples/pricing/.build/mutastic/mutation.html
     Score  75.0%   FAIL  Below the threshold of 80: 1 missed, 0 not covered.
```

The same gap, at the new edge. An order of exactly 250 gets 20 off:

<!-- added to: samples/pricing/Tests/PricingTests/PricingTests.swift -->
```swift
@Test func loyaltyCreditAtThe250Edge() {
  #expect(Pricing().loyaltyCredit(total: 250) == 20)
}
```

```sh
mutastic verify m8a0288b4 samples/pricing
```

<!-- output: test-first-refactor/verify-250 -->
```text
mutastic: m8a0288b4 is caught by PricingTests.loyaltyCreditAtThe250Edge()
```

Don't commit yet: this cycle has a refactor in it.

## Refactor

The three `if`s say one thing three times: from this total up, this credit, the highest tier first.
A fourth tier would be a fourth copy. The tiers are data, so the refactor is to hold them as data, a
table, read by one loop.

### Start from green

A refactor starts where the cycle is done: the suite passes, and every mutant on the cycle's lines
is caught.

```sh
mutastic run samples/pricing --since=HEAD
```

<!-- output: test-first-refactor/before -->
```text

     Files  1 clean
   Mutants  ✓ 4 caught (4)
   Changed  4 lines in 1 file since HEAD
     Build  one build of every mutant, 1 round (build)
 Test runs  23 (40 without coverage selection)
  Start at  22:29:24
  Duration  1.1s (setup 33ms, build 894ms, coverage 64ms, mutants 50ms, reports 27ms)
     Tests  10 on swift 6.3.3 · 4 workers
   Reports  samples/pricing/.build/mutastic/mutation.json · samples/pricing/.build/mutastic/mutation.html
     Score  100.0%   PASS  Every mutant was caught.
```

### Change the structure

In place of `loyaltyCredit`, the table and the loop:

<!-- changed in: samples/pricing/Sources/Pricing/Pricing.swift -->
```swift
/// The loyalty tiers, highest first: from this total up, this credit.
private static let loyaltyTiers = [
  (from: 250, credit: 20), (from: 100, credit: 10), (from: 30, credit: 5),
]

/// For loyal customers: 5 off orders of 30 or more, 10 off from 100, and 20 off from 250.
public func loyaltyCredit(total: Int) -> Int {
  for tier in Self.loyaltyTiers where total >= tier.from {
    return tier.credit
  }
  return 0
}
```

No test changes: a refactor changes structure only, and the tests are what say it kept the
behaviour. The whole suite passes.

### Run mutastic again

```sh
mutastic run samples/pricing --since=HEAD
```

<!-- output: test-first-refactor/after -->
```text

     Files  1 clean
   Mutants  ✓ 4 caught (4)
   Changed  8 lines in 1 file since HEAD
     Build  one build of every mutant, 1 round (build)
 Test runs  27 (40 without coverage selection)
  Start at  22:29:25
  Duration  1.2s (setup 32ms, build 940ms, coverage 64ms, mutants 49ms, reports 27ms)
     Tests  10 on swift 6.3.3 · 4 workers
   Reports  samples/pricing/.build/mutastic/mutation.json · samples/pricing/.build/mutastic/mutation.html
     Score  100.0%   PASS  Every mutant was caught.
```

The table and the loop are new since `HEAD`, so these are the new shape's mutants: the loop's `>=`
changed to `>`, its condition always true and always false, and `tier.credit` returned as `0`. The
table's numbers have no mutants, as the numbers in the `if`s had none: the tests at each tier and
its edge are what check them. The tests still pin every behaviour of the new shape, with none of
them changed: the refactor is safe. Commit; the
commit is the next cycle's `HEAD`.

An id names a mutant by its function, its change, and which of that change it is in the function:
the first `>=` in `loyaltyCredit` was `m8a0288b4` at 30, at 100 and at 250, as each `verify` above
shows, and it's `m8a0288b4` again in the loop, though the code around it is new. An id follows the
change, not the line, so after a refactor compare what's caught, not ids.

## Had a mutant been missed

Before the refactor, the tests caught every mutant on the cycle's lines. A mutant missed after it
means one of two things. The refactor wasn't only structure: it added behaviour no test asks for,
such as a default for a case the `if`s never had. Or the tests stopped pinning something: a test
was changed or taken out with the refactor, which a refactor never needs.

Either way, don't write a test for the miss there and then. Undo that part of the change. If the
behaviour is one you want, add it test first, in a cycle of its own, where its test fails until the
code does it.
