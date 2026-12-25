# Coverage and mutants

A test can run every line of your code, and both sides of every `if`, without checking what any of
it does. Coverage scores it the same as a test that checks everything, so the report is green
while the tests would pass on code that's wrong. mutastic asks the question coverage can't: it
puts a small bug in the code, runs the tests, and tells you when they don't notice.

This page measures one small example both ways, with tests that check too little and tests that
check the results. Coverage can't tell them apart, and mutastic can. Then it shows where mutants
reach past coverage even for good tests.

## Three ways to measure tests

- **Line coverage** asks which lines ran. A line no test runs is untested, for sure. A line that
  ran may be untested too: running it isn't checking it.
- **Branch coverage** asks which way each decision went: whether the tests took each `if` both
  ways. It still doesn't look at what the tests assert.
- **Mutation testing** asks whether the tests would notice a bug. mutastic makes one small change
  to the code at a time, a mutant, and runs the tests that reach it. A mutant they catch is code
  they check. One they miss is a gap, on a line coverage counts as tested.

## The example

The example, `samples/checkout`, works out what an order costs:

<!-- from: samples/checkout/Sources/Checkout/Checkout.swift -->
```swift
/// What an order costs.
public struct Checkout: Sendable {
  public init() {}

  /// 10% off orders of 100 or more.
  public func discount(total: Int) -> Int {
    if total >= 100 {
      return total / 10
    }
    return 0
  }

  /// What `quantity` items at `price` each cost, less any
  /// discount, which goes on the receipt.
  public func pay(
    quantity: Int, price: Int, receipt: inout [String]
  ) -> Int {
    let total = quantity * price
    let off = discount(total: total)
    receipt.append("discount \(off)")
    return total - off
  }
}
```

## Two sets of tests, the same coverage

Its tests run every line, and take the `if` both ways: a big order gets the discount and a small
one doesn't. But one checks only that a big order costs less than 250, and the other checks
nothing at all:

<!-- from: samples/checkout/Tests/CheckoutTests/CheckoutTests.swift -->
```swift
import Checkout
import Testing

@Test func bigOrdersGetADiscount() {
  var receipt: [String] = []
  let paid = Checkout().pay(
    quantity: 1, price: 250, receipt: &receipt)
  #expect(paid < 250)
}

@Test func smallOrdersPayFullPrice() {
  var receipt: [String] = []
  _ = Checkout().pay(quantity: 1, price: 50, receipt: &receipt)
}
```

These check the results: what each order costs, and what goes on the receipt.

<!-- changed in: samples/checkout/Tests/CheckoutTests/CheckoutTests.swift -->
```swift
@Test func bigOrdersGetADiscount() {
  var receipt: [String] = []
  let paid = Checkout().pay(
    quantity: 1, price: 250, receipt: &receipt)
  #expect(paid == 225)
  #expect(receipt == ["discount 25"])
}

@Test func smallOrdersPayFullPrice() {
  var receipt: [String] = []
  let paid = Checkout().pay(
    quantity: 1, price: 50, receipt: &receipt)
  #expect(paid == 50)
  #expect(receipt == ["discount 0"])
}
```

The Swift toolchain's `llvm-cov` measures their coverage, from a test run with coverage on, one
test at a time: its counters aren't atomic, so tests side by side can lose a count and show a line
as missed. On Linux the tests are in `checkoutPackageTests.xctest`:

```sh
swift test --enable-code-coverage --no-parallel \
  --package-path samples/checkout
llvm-cov export -format=lcov -summary-only \
  -instr-profile \
  samples/checkout/.build/debug/codecov/default.profdata \
  samples/checkout/.build/debug/checkoutPackageTests.xctest \
  -ignore-filename-regex='(\.build|Tests)/'
```

On macOS, `llvm-cov` is Xcode's, run as `xcrun llvm-cov`, and the tests are in a bundle in
`samples/checkout/.build/debug`:

- up to Xcode 26: `checkoutPackageTests.xctest/Contents/MacOS/checkoutPackageTests`
- from Xcode 27: `CheckoutTests.xctest/Contents/MacOS/CheckoutTests`, named after the test target

With the tests that check too little:

<!-- output: coverage-and-mutants/llvm-cov-weak -->
```text
SF:/home/you/project/samples/checkout/Sources/Checkout/Checkout.swift
FNF:3
FNH:3
BRF:0
BRH:0
LF:13
LH:13
end_of_record
```

With the tests that check the results:

<!-- output: coverage-and-mutants/llvm-cov-strong -->
```text
SF:/home/you/project/samples/checkout/Sources/Checkout/Checkout.swift
FNF:3
FNH:3
BRF:0
BRH:0
LF:13
LH:13
end_of_record
```

The same, to the last line. In lcov's terms, `LF` is the lines found and `LH` the lines hit, and
`FNF` and `FNH` the same for functions: every one ran, both times. `BRF` and `BRH`, the branches,
are 0 because `llvm-cov` counts no branches in Swift.

## What mutastic sees

The tests that check too little:

```sh
mutastic run samples/checkout --format=concise
```

<!-- output: coverage-and-mutants/weak -->
```text

 Missed ────────────────────────────────────────────────────────────
 ✗ Sources/Checkout/Checkout.swift:7 no test checks discount() at total == 100 m43d84c50,m35f672d7
 ✗ Sources/Checkout/Checkout.swift:8 tests pass even when / becomes * in discount() md9aee958
 ✗ Sources/Checkout/Checkout.swift:10 no test checks discount() returning 0 here m654d7ba3
 ✗ Sources/Checkout/Checkout.swift:18 tests pass even when * becomes / in pay() meb564ded
 ✗ Sources/Checkout/Checkout.swift:20 no test checks what receipt.append("discount \(off)") does in pay() mfb65b39e
 ✗ Sources/Checkout/Checkout.swift:21 no test checks what pay() returns here m2f1dc17a

 hint: mutastic next samples/checkout   (the 7 missed mutants one at a time, the one most worth a test first)

     Files  0 clean | 1 with misses
   Mutants  ✓ 3 caught · ✗ 7 missed (10)
  Worst at  Checkout.discount() 4 ✗ · Checkout.pay() 3 ✗
     Build  one build of every mutant, 1 round (build)
 Test runs  17 (20 without coverage selection)
  Start at  04:08:26
  Duration  13.2s (setup 429ms, build 12.0s, coverage 97ms, mutants 508ms, checking 52ms, reports 62ms)
     Tests  2 on swift 6.3.3 · 4 workers
   Reports  samples/checkout/.build/mutastic/mutation.json · samples/checkout/.build/mutastic/mutation.html
     Score  30.0%   FAIL  Below the threshold of 80: 7 missed, 0 not covered.
```

Each mutant under `Missed` is a bug those tests let through, on code that coverage counts as
tested. With the tests that check the results, mutastic catches all of them but one, and that one
is the first of the next section.

## Where mutants go further than coverage

### Boundaries

The tests that check the results take the `if` both ways, at 50 and 250. Branch coverage asks for
nothing more. But no test is at 100, so `>=` and `>` give the same answer on every test, and the
off-by-one bug passes:

```sh
mutastic run samples/checkout
```

<!-- output: coverage-and-mutants/strong -->
```text

 Missed ────────────────────────────────────────────────────────────

 ❯ Sources/Checkout/Checkout.swift  1 missed in 1 function

  ✗ MISSED  no test checks discount() at total == 100
   ┌─ Sources/Checkout/Checkout.swift:7
   │
 6 │   public func discount(total: Int) -> Int {
 7 │     if total >= 100 {
   │              ^^ >= changed to >
 8 │       return total / 10
   │
   = mutant  - if total >= 100 {
             + if total > 100 {
   = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary
   = note: every test calls discount() away from the boundary
           inputs seen: 50, 250 (none is 100)
           covered by CheckoutTests.bigOrdersGetADiscount(), CheckoutTests.smallOrdersPayFullPrice() (all 2 covering tests still pass)
   = help: test discount() with total = 100 and assert the result

           // in Tests/CheckoutTests/CheckoutTests.swift
           @Test func discountAtTheTotalEdge() {
             #expect(Checkout().discount(total: 100) == 10) // today 10 · with this mutant 0
           }
           check today's value is the one you intend: the test pins what the code does now

   done when  mutastic verify m43d84c50 samples/checkout passes
   reproduce  mutastic run --only=m43d84c50 samples/checkout
   or ignore  mutastic ignore m43d84c50 --reason="<why>" samples/checkout

 hint: mutastic explain m43d84c50 samples/checkout   (why no test catches it; then mutastic verify m43d84c50 samples/checkout once one does)

     Files  0 clean | 1 with misses
   Mutants  ✓ 9 caught · ✗ 1 missed (10)
  Worst at  Checkout.discount() 1 ✗
     Build  one build of every mutant, 1 round (build)
 Test runs  17 (20 without coverage selection)
  Start at  04:09:04
  Duration  3.5s (setup 160ms, build 2.9s, coverage 43ms, mutants 229ms, checking 40ms, reports 62ms)
     Tests  2 on swift 6.3.3 · 4 workers
   Reports  samples/checkout/.build/mutastic/mutation.json · samples/checkout/.build/mutastic/mutation.html
     Score  90.0%   PASS  1 missed, above the threshold of 80.  ▲ 60.0 vs last run (code changed)
```

The card asks for a test at 100. Here's that one, through `pay()` as the others go, and one just
below the edge, so the edge is pinned from both sides:

<!-- added to: samples/checkout/Tests/CheckoutTests/CheckoutTests.swift -->
```swift
@Test func ordersOf100GetADiscount() {
  var receipt: [String] = []
  let paid = Checkout().pay(
    quantity: 1, price: 100, receipt: &receipt)
  #expect(paid == 90)
}

@Test func ordersJustUnder100PayFullPrice() {
  var receipt: [String] = []
  let paid = Checkout().pay(
    quantity: 1, price: 99, receipt: &receipt)
  #expect(paid == 99)
}
```

Now the run catches every mutant:

```sh
mutastic run samples/checkout
```

<!-- output: coverage-and-mutants/edges -->
```text

     Files  1 clean
   Mutants  ✓ 10 caught (10)
     Build  one build of every mutant, 1 round (build)
 Test runs  34 (40 without coverage selection)
  Start at  22:29:14
  Duration  1.2s (setup 27ms, build 980ms, coverage 23ms, mutants 92ms, reports 23ms)
     Tests  4 on swift 6.3.3 · 4 workers
   Reports  samples/checkout/.build/mutastic/mutation.json · samples/checkout/.build/mutastic/mutation.html
     Score  100.0%   PASS  Every mutant was caught.  ▲ 10.0 vs last run (code changed)
```

### Arithmetic

Every test buys one item, and 1 / 250 is 0. With `*` changed to `/`, `pay()` charges nothing, and
nothing is less than 250, so the test that checks too little still passes. Coverage counted the
line; nothing checked what it worked out.

<!-- output: coverage-and-mutants/arithmetic -->
```text
  ✗ MISSED  tests pass even when * becomes / in pay()
    ┌─ Sources/Checkout/Checkout.swift:18
    │
 17 │   ) -> Int {
 18 │     let total = quantity * price
    │                          ^ * changed to /
 19 │     let off = discount(total: total)
    │
    = mutant  - let total = quantity * price
              + let total = quantity / price
    = operator  mutastic/math · https://docs.mutastic.io/swift/operators/arithmetic/#math
    = note: inputs seen: price = 50, 250; quantity = 1
            covered by CheckoutTests.bigOrdersGetADiscount(), CheckoutTests.smallOrdersPayFullPrice() (all 2 covering tests still pass)
    = help: use inputs where quantity * price and quantity / price differ, and assert the result

    done when  mutastic verify meb564ded samples/checkout passes
```

### Return values

A test that checks only which way a value went passes for a wrong value too. `pay()` returning 0
is less than 250:

<!-- output: coverage-and-mutants/returns -->
```text
  ✗ MISSED  no test checks what pay() returns here
    ┌─ Sources/Checkout/Checkout.swift:21
    │
 20 │     receipt.append("discount \(off)")
 21 │     return total - off
    │            ^^^^^^^^^^^ now returns 0
 22 │   }
    │
    = mutant  - return total - off
              + return 0
    = operator  mutastic/return-value · https://docs.mutastic.io/swift/operators/returns/#return-value
    = note: tests reach this return, but none fails when it returns 0
            inputs seen: price = 50, 250; quantity = 1
            covered by CheckoutTests.bigOrdersGetADiscount(), CheckoutTests.smallOrdersPayFullPrice() (all 2 covering tests still pass)
    = help: assert the value pay() returns on this path, with inputs where it isn't 0

    done when  mutastic verify m2f1dc17a samples/checkout passes
```

### Removed calls

The receipt is what the customer sees, and neither test looks at it. With the line that writes it
gone, both pass:

<!-- output: coverage-and-mutants/calls -->
```text
  ✗ MISSED  no test checks what receipt.append("discount \(off)") does in pay()
    ┌─ Sources/Checkout/Checkout.swift:20
    │
 19 │     let off = discount(total: total)
 20 │     receipt.append("discount \(off)")
    │     ^^^^^^^^^^^^^^ removed
 21 │     return total - off
    │
    = mutant  - receipt.append("discount \(off)")
    = operator  mutastic/remove-void-call · https://docs.mutastic.io/swift/operators/calls/#remove-void-call
    = note: inputs seen: price = 50, 250; quantity = 1
            covered by CheckoutTests.bigOrdersGetADiscount(), CheckoutTests.smallOrdersPayFullPrice() (all 2 covering tests still pass)
    = help: assert what receipt.append("discount \(off)") changes, in a test of pay()

    done when  mutastic verify mfb65b39e samples/checkout passes
```

The tests that check the results catch all three: they check what `pay()` returns and what's on
the receipt.

## When the defaults aren't enough

A run uses the `defaults` set of operators: the changes most likely to find a gap worth a test.
`--operators=stronger` adds more. Before you pay for a run, `mutastic mutants` lists what it would
make, and runs no test:

```sh
mutastic mutants samples/checkout --operators=stronger
```

<!-- output: coverage-and-mutants/stronger-mutants -->
```text
mea515d6d Sources/Checkout/Checkout.swift:7:8 mutastic/remove-conditional total >= 100 is always false in Checkout.discount
m35f672d7 Sources/Checkout/Checkout.swift:7:8 mutastic/remove-conditional total >= 100 is always true in Checkout.discount
m43d84c50 Sources/Checkout/Checkout.swift:7:14 mutastic/boundary >= becomes > in Checkout.discount
m1e55bbaa Sources/Checkout/Checkout.swift:7:14 mutastic/comparison >= becomes == in Checkout.discount
m574c56a3 Sources/Checkout/Checkout.swift:7:14 mutastic/other-comparison >= becomes != in Checkout.discount
m4fd20d36 Sources/Checkout/Checkout.swift:7:14 mutastic/other-comparison >= becomes < in Checkout.discount
m4acba1ec Sources/Checkout/Checkout.swift:7:14 mutastic/other-comparison >= becomes <= in Checkout.discount
md575608e Sources/Checkout/Checkout.swift:8:14 mutastic/return-value returns 0 instead in Checkout.discount
m2157d614 Sources/Checkout/Checkout.swift:8:20 mutastic/other-arithmetic total / 10 becomes total % 10 in Checkout.discount
m774ea927 Sources/Checkout/Checkout.swift:8:20 mutastic/other-arithmetic total / 10 becomes total + 10 in Checkout.discount
m0de4ee22 Sources/Checkout/Checkout.swift:8:20 mutastic/other-arithmetic total / 10 becomes total - 10 in Checkout.discount
md9aee958 Sources/Checkout/Checkout.swift:8:20 mutastic/math / becomes * in Checkout.discount
m654d7ba3 Sources/Checkout/Checkout.swift:10:12 mutastic/return-value returns 1 instead in Checkout.discount
mc6a57a33 Sources/Checkout/Checkout.swift:18:26 mutastic/other-arithmetic quantity * price becomes quantity % price in Checkout.pay
m135d6b09 Sources/Checkout/Checkout.swift:18:26 mutastic/other-arithmetic quantity * price becomes quantity + price in Checkout.pay
mf0937ac2 Sources/Checkout/Checkout.swift:18:26 mutastic/other-arithmetic quantity * price becomes quantity - price in Checkout.pay
meb564ded Sources/Checkout/Checkout.swift:18:26 mutastic/math * becomes / in Checkout.pay
mfb65b39e Sources/Checkout/Checkout.swift:20:5 mutastic/remove-void-call receipt.append("discount \(off)") is removed in Checkout.pay
m2f1dc17a Sources/Checkout/Checkout.swift:21:12 mutastic/return-value returns 0 instead in Checkout.pay
m032e6a8e Sources/Checkout/Checkout.swift:21:18 mutastic/other-arithmetic total - off becomes total % off in Checkout.pay
m1a4b3e34 Sources/Checkout/Checkout.swift:21:18 mutastic/other-arithmetic total - off becomes total * off in Checkout.pay
medda123a Sources/Checkout/Checkout.swift:21:18 mutastic/other-arithmetic total - off becomes total / off in Checkout.pay
mc3bd87e1 Sources/Checkout/Checkout.swift:21:18 mutastic/math - becomes + in Checkout.pay
estimate: 13 more mutants than defaults, up to 953ms more of tests, from the run of 1 Dec 2026 23:51 UTC
23 mutants
```

Here the tests that check the results catch every one of them too:

```sh
mutastic run samples/checkout --operators=stronger
```

<!-- output: coverage-and-mutants/stronger -->
```text

     Files  1 clean
   Mutants  ✓ 23 caught (23)
     Build  one build of every mutant, 1 round (build)
 Test runs  80 (92 without coverage selection)
  Start at  22:29:17
  Duration  1.2s (setup 29ms, build 844ms, coverage 23ms, mutants 221ms, reports 25ms)
     Tests  4 on swift 6.3.3 · 4 workers
   Reports  samples/checkout/.build/mutastic/mutation.json · samples/checkout/.build/mutastic/mutation.html
     Score  100.0%   PASS  Every mutant was caught.  · not compared with the last run, which used other operators (defaults)
```

The Java and Rust editions' `stronger` sets each find one more here, a mutant that keeps only one
side of `quantity * price`: every test buys one item, so `price` alone gives the same total. The
Swift edition makes no such mutant yet, so a test that buys more than one is still worth writing.

## Which to use

- **Coverage finds what no test runs.** That's worth knowing, and cheap to measure. mutastic lists
  it too, under `Not covered`.
- **A coverage gate says the tests ran the code. mutastic's score says they checked it.** A score
  can't be raised by calling code without checking it, which a coverage number can.
- **The defaults first, `stronger` when they're all caught.** It finds more gaps, at the cost of
  more mutants to run.
