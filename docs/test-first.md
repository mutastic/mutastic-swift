# Working test-first

One cycle, on `samples/pricing`, with every command and what it prints: a test from the spec, the
least code that passes it, mutastic on the cycle's lines, the tests its cards ask for, and a
commit. [Working test-first](https://docs.mutastic.io/concepts/test-first/) says why mutastic
comes where it does, and why tests written first still need checking.

The spec for this cycle: loyal customers get 5 off orders of 30 or more.

## Before you start

Run these from the root of a clone of the Swift edition's repository, as in
[Getting started](getting-started.md). Start from a clean tree, and commit at the end of each
cycle, not before: `--since=HEAD` runs the mutants on the lines changed since the last commit,
uncommitted and new files included, so the commit marks where the cycle started.

## Write one failing test

At the end of `samples/pricing/Tests/PricingTests/PricingTests.swift`:

<!-- added to: samples/pricing/Tests/PricingTests/PricingTests.swift -->
```swift
// Loyal customers get 5 off orders of 30 or more.
@Test func loyalCustomersGetFiveOff() {
  #expect(Pricing().loyaltyCredit(total: 50) == 5)
}
```

And just enough code for it to compile, at the end of `struct Pricing` in
`samples/pricing/Sources/Pricing/Pricing.swift`:

<!-- added to: samples/pricing/Sources/Pricing/Pricing.swift -->
```swift
/// 5 off orders of 30 or more, for loyal customers.
public func loyaltyCredit(total: Int) -> Int {
  0
}
```

The test fails, so mutastic won't run yet: a test that fails with no mutant in would look as if it
caught every mutant.

```sh
mutastic run samples/pricing
```

<!-- output: test-first/red -->
```text
mutastic: PricingTests.loyalCustomersGetFiveOff() fails without any mutant, so mutastic can't judge one.
It failed: Expectation failed: (Pricing().loyaltyCredit(total: 50) → 0) == 5
To run without it until it's fixed, list it under exclude-tests: in mutastic.yaml with a reason, or for this run add --exclude-tests='PricingTests.loyalCustomersGetFiveOff()'
Its output is in samples/pricing/.build/mutastic/tests.log. To run it alone:
  swift test --package-path samples/pricing --filter 'PricingTests\.loyalCustomersGetFiveOff\(\)'
```

## Make it pass with the least code

In place of `loyaltyCredit`:

<!-- changed in: samples/pricing/Sources/Pricing/Pricing.swift -->
```swift
/// 5 off orders of 30 or more, for loyal customers.
public func loyaltyCredit(total: Int) -> Int {
  if total >= 30 {
    return 5
  }
  return 0
}
```

The whole suite passes.

## Run mutastic on the cycle

```sh
mutastic run samples/pricing --since=HEAD
```

<!-- output: test-first/run -->
```text

 Missed ────────────────────────────────────────────────────────────

 ❯ Sources/Pricing/Pricing.swift  2 missed in 1 function

  ✗ MISSED  no test checks loyaltyCredit() at total == 30 · m8a0288b4
    ┌─ Sources/Pricing/Pricing.swift:28
    │
 27 │   public func loyaltyCredit(total: Int) -> Int {
 28 │     if total >= 30 {
    │              ^^ >= changed to >
 29 │       return 5
    │
    = mutant  - if total >= 30 {
              + if total > 30 {
    = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary
    = also    ✗ no test needs total >= 30 to be false in loyaltyCredit() · m365d3cc7
              + if true {
    = note: every test calls loyaltyCredit() away from the boundary
            inputs seen: 50 (none is 30)
            covered by PricingTests.loyalCustomersGetFiveOff() (its 1 covering test still passes)
    = help: one test for each mutant

            test loyaltyCredit() with total = 30 and assert the result · m8a0288b4
            // in Tests/PricingTests/PricingTests.swift
            @Test func loyaltyCreditAtTheTotalEdge() {
              #expect(Pricing().loyaltyCredit(total: 30) == 5) // today 5 · with m8a0288b4 0
            }
            check today's value is the one you intend: the test pins what the code does now

            add a test where total >= 30 is false, and assert what loyaltyCredit() does then · m365d3cc7
            // in Tests/PricingTests/PricingTests.swift
            @Test func loyaltyCreditJustBelowTheTotalEdge() {
              #expect(Pricing().loyaltyCredit(total: 29) == 0) // today 0 · with m365d3cc7 5
            }
            check today's value is the one you intend: the test pins what the code does now

    done when  mutastic verify m8a0288b4,m365d3cc7 samples/pricing passes
    reproduce  mutastic run --only=m8a0288b4,m365d3cc7 samples/pricing
    or ignore  mutastic ignore <id> --reason="<why>" samples/pricing for each of m8a0288b4, m365d3cc7

 Not covered (no test reaches these lines)
   ○ Sources/Pricing/Pricing.swift:31 loyaltyCredit() (1 mutant)
     try: #expect(Pricing().loyaltyCredit(total: 0) == 0)

 Next: mutastic verify <id> samples/pricing · mutastic run --only=<id> samples/pricing · mutastic explain <id> samples/pricing

     Files  0 clean | 1 with misses (1)
   Mutants  ✓ 2 caught · ✗ 2 missed · ○ 1 not covered (5)
   Changed  8 lines in 1 file since HEAD
  Worst at  Pricing.loyaltyCredit() 2 ✗
     Build  one build of every mutant, 1 round (build)
 Test runs  4 (16 without coverage selection)
  Start at  12:58:04
  Duration  1.1s (setup 30ms, build 921ms, coverage 23ms, mutants 91ms, checking 21ms, reports 23ms)
     Tests  4 on swift 6.3.3 · 4 workers
   Reports  samples/pricing/.build/mutastic/mutation.json · samples/pricing/.build/mutastic/mutation.html
     Score  40.0%   FAIL  Below the threshold of 80: 2 missed, 1 not covered.  · 50.0% where tests reach
```

The one test is at 50, so nothing checks the edge at 30, nothing checks an order below it, and no
test reaches the last `return 0` at all: the code ran ahead of its tests. The card suggests a test
for each, and `try:` an assertion that reaches the last line, which the card's test below 30 does
too.

## Write the card's tests

Check each value against the spec before you keep it: an order of exactly 30 gets 5 off, and one of
29 gets nothing. Here both are what the spec asks for. Had one not been, the test would keep the
spec's value and fail on today's code: that's a bug found, and the cycle goes back to green.

<!-- added to: samples/pricing/Tests/PricingTests/PricingTests.swift -->
```swift
@Test func loyaltyCreditAtTheTotalEdge() {
  #expect(Pricing().loyaltyCredit(total: 30) == 5)
}

@Test func loyaltyCreditJustBelowTheTotalEdge() {
  #expect(Pricing().loyaltyCredit(total: 29) == 0)
}
```

`verify` is the card's red and green: it fails until a test catches each mutant, and passes now.

```sh
mutastic verify m8a0288b4,m365d3cc7 samples/pricing
```

<!-- output: test-first/verify -->
```text
mutastic: m365d3cc7 is caught by PricingTests.loyaltyCreditJustBelowTheTotalEdge()
mutastic: m8a0288b4 is caught by PricingTests.loyaltyCreditAtTheTotalEdge()
```

## A mutant you can't catch

A mutant no test could catch, because its case can't happen or no caller can see the change, is
proposed for a person to ignore, with its reason (see
[Equivalent mutants](https://docs.mutastic.io/concepts/equivalence/)). Don't change the code so
the mutant can't exist: that hides what it found.

## Refactor, run again, commit

Change the structure if it needs it, with the suite green, and run the cycle again. This cycle's
code is one `if`, with nothing to refactor, so here the run only confirms the cycle:
[Working test-first: the refactor](test-first-refactor.md) carries on to a refactor the code does
need.

```sh
mutastic run samples/pricing --since=HEAD
```

<!-- output: test-first/again -->
```text

     Files  1 clean (1)
   Mutants  ✓ 5 caught (5)
   Changed  8 lines in 1 file since HEAD
     Build  one build of every mutant, 1 round (build)
 Test runs  12 (30 without coverage selection)
  Start at  12:44:17
  Duration  822ms (setup 30ms, build 591ms, coverage 43ms, mutants 90ms, reports 22ms)
     Tests  6 on swift 6.3.3 · 4 workers
   Reports  samples/pricing/.build/mutastic/mutation.json · samples/pricing/.build/mutastic/mutation.html
     Score  100.0%   PASS  Every mutant was caught.
```

Then commit. The commit is the next cycle's `HEAD`.

## One card at a time

`mutastic next --since=HEAD` gives the cycle's missed mutants one at a time, the one most worth a
test first, in place of the whole run.

## Agents

A coding agent runs the same cycle through the agent format and the gate, whose one rule for it is
the agent format's `rules:` line: add or change tests only, and never change production code to
make a mutant go away. [Working test-first: with an agent](test-first-agent.md) gives an agent this
cycle, and shows what it sees at each step.
