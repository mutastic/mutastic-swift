# Equivalent mutants

A mutant no test can catch asks for a test that can't exist. A mutant is **equivalent** when no
input can tell it apart from the original: the code changed, but what it does didn't. Counted as
missed, it lowers the score for nothing and sends people, and coding agents, looking for a gap
that isn't there. So mutastic skips the ones it can prove, says why, and gives you a way to record
the ones it can't.

## What mutastic skips on its own

mutastic skips a mutant as equivalent only where the code around it proves it, and says why with
the mutant (`equivalent: …`). The mutant keeps its id, and stays out of the score. Each example is
from `samples/equivalence`, and each output is what `mutastic explain` says of the skipped mutant.

**A guard already ruled out the edge.** A boundary mutant only changes what happens when the two
sides are equal. After a `guard` that they differ, they never are:

<!-- from: samples/equivalence/Sources/Equivalence/Steps.swift -->
```swift
public func direction(_ step: Int) -> Int {
  guard step != 0 else { return 0 }
  return step > 0 ? 1 : -1
}
```

<!-- output: equivalence/guarded -->
```text

  SKIPPED  equivalent: differs only when step is 0. That can't happen because the guard step != 0 before it rules it out.
   ┌─ Sources/Equivalence/Steps.swift:4
   │
 3 │   guard step != 0 else { return 0 }
 4 │   return step > 0 ? 1 : -1
   │               ^ > changed to >=
 5 │ }
   │
   = mutant  - return step > 0 ? 1 : -1
             + return step >= 0 ? 1 : -1
   = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary

   reproduce  mutastic run --only=m5a6a4036 samples/equivalence

 About this mutant ───────────────────────────────────────────────
    = change    return step > 0 ? 1 : -1 → return step >= 0 ? 1 : -1
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/boundary: `<` becomes `<=`, `>=` becomes `>`, and the other way round. It
                finds the off-by-one at the edge of a rule, free delivery from 50 say, which tests
                that only try values far from the edge never notice.
    = id        m5a6a4036: `m` and the first 8 hex digits of its fingerprint, 5a6a40365fcab3bb, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `return step > 0 ? 1 : -1` in direction, line 4, column 15: the function's site 4,
                counting from 1 in source order
    = last run  none yet: `run` or `next` records one
```

The guard can be the `if` or `guard` around the comparison or before it, the `else` of an
`if a == b`, an `if a == b` before it that leaves, an earlier condition of the same `if`, or the
left of an `&&` or `||`. Each side must be an integer literal, or a whole number that can't
change: a parameter or a `let` with its integer type written, bound once, or a `let` stored
property.

**Both sides give the same value at the edge.** Here, at `first == second`, either side is the same:

<!-- from: samples/equivalence/Sources/Equivalence/Steps.swift -->
```swift
public func higher(_ first: Int, _ second: Int) -> Int {
  first > second ? first : second
}
```

<!-- output: equivalence/edge -->
```text

  SKIPPED  equivalent: both sides give the same value at the edge
    ┌─ Sources/Equivalence/Steps.swift:9
    │
  8 │ public func higher(_ first: Int, _ second: Int) -> Int {
  9 │   first > second ? first : second
    │         ^ > changed to >=
 10 │ }
    │
    = mutant  - first > second ? first : second
              + first >= second ? first : second
    = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary

    reproduce  mutastic run --only=m529c0bf8 samples/equivalence

 About this mutant ───────────────────────────────────────────────
    = change    first > second ? first : second → first >= second ? first : second
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/boundary: `<` becomes `<=`, `>=` becomes `>`, and the other way round. It
                finds the off-by-one at the edge of a rule, free delivery from 50 say, which tests
                that only try values far from the edge never notice.
    = id        m529c0bf8: `m` and the first 8 hex digits of its fingerprint, 529c0bf873ae9221, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `first > second ? first : second` in higher, line 9, column 9: the function's site
                1, counting from 1 in source order
    = last run  none yet: `run` or `next` records one
```

The comparison must be the whole condition of an `if` or a `?:`, deciding one thing: an
assignment of one side to the other (`if x > largest { largest = x }`), or one side in each
branch. Each side must be an integer literal or a whole number of a type the source writes.

**The test before it already decides the edge.** A boundary mutant differs from the code at one
value only, its edge. Where the test before it in an `||` or `&&` already decides that value, the
changed test is never asked there. Here, 250 is already over 100:

<!-- from: samples/equivalence/Sources/Equivalence/Steps.swift -->
```swift
public func isSignedFor(_ total: Int) -> Bool {
  total > 100 || total > 250
}
```

<!-- output: equivalence/decided -->
```text

  SKIPPED  equivalent: differs only when total is 250. That can't happen because the total > 100 before it already decides that value, so this test never sees it.
    ┌─ Sources/Equivalence/Steps.swift:19
    │
 18 │ public func isSignedFor(_ total: Int) -> Bool {
 19 │   total > 100 || total > 250
    │                        ^ > changed to >=
 20 │ }
    │
    = mutant  - total > 100 || total > 250
              + total > 100 || total >= 250
    = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary

    reproduce  mutastic run --only=m8729a03d samples/equivalence

 About this mutant ───────────────────────────────────────────────
    = change    total > 100 || total > 250 → total > 100 || total >= 250
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/boundary: `<` becomes `<=`, `>=` becomes `>`, and the other way round. It
                finds the off-by-one at the edge of a rule, free delivery from 50 say, which tests
                that only try values far from the edge never notice.
    = id        m8729a03d: `m` and the first 8 hex digits of its fingerprint, 8729a03d14bdc3da, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `total > 100 || total > 250` in isSignedFor, line 19, column 24: the function's site
                1, counting from 1 in source order
    = last run  none yet: `run` or `next` records one
```

An `&&` whose earlier test fails at the edge is the same, `a >= 2` in `a > 3 && a >= 2` say, and so
is an earlier condition of the same `if`, `guard` or `while`: `if a > 3, a >= 2`. Both tests must
compare the same whole number with an integer literal, and the number must be one that can't
change, as above.

**An unsigned value can't be below 0.** `count > 0` becoming `count != 0` differs only when
`count` is below 0, which a `UInt` never is:

<!-- from: samples/equivalence/Sources/Equivalence/Steps.swift -->
```swift
public func hasItems(count: UInt) -> Bool {
  count > 0
}
```

<!-- output: equivalence/never-negative -->
```text

  SKIPPED  equivalent: differs only when count is below 0. That can't happen because `count` is a `UInt`.
    ┌─ Sources/Equivalence/Steps.swift:14
    │
 13 │ public func hasItems(count: UInt) -> Bool {
 14 │   count > 0
    │         ^ > changed to !=
 15 │ }
    │
    = mutant  - count > 0
              + count != 0
    = operator  mutastic/comparison · https://docs.mutastic.io/swift/operators/conditions/#comparison

    reproduce  mutastic run --only=m15410ef2 samples/equivalence

 About this mutant ───────────────────────────────────────────────
    = change    count > 0 → count != 0
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/comparison: `<` and `>` become `!=`, `<=` and `>=` become `==`, `==`
                becomes `<=` and `>=`, and `!=` becomes `<` and `>`: each agrees with the original
                on one side of the edge, so only a test on the other side tells them apart.
    = id        m15410ef2: `m` and the first 8 hex digits of its fingerprint, 15410ef2b53e0544, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `count > 0` in hasItems, line 14, column 9: the function's site 1, counting from 1
                in source order
    = last run  none yet: `run` or `next` records one
```

The same goes for `count >= 0` made always true. The value must be one the source proves
unsigned: a type written `UInt` or `UInt8` to `UInt64`, a value made one, `UInt(x)`, or
arithmetic on those. A collection's `count` isn't: a type of your own can give it as it likes.

## A check that only picks between a fast way and a safe way

Some code has two ways to the same answer: a fast one that only works on some inputs, and a safe
one that works on all of them. Change the check that picks between them so it sends more inputs
down the safe way, and the answer stays the same:

<!-- from: samples/fastpath/Sources/FastPath/Digits.swift -->
```swift
public func read(_ digits: String) -> Int? {
  if digits.utf8.count > 9 {
    return Int(digits)
  }
  var value: Int32 = 0
  for digit in digits.utf8 {
    value = value * 10 + Int32(digit - 48)
  }
  return Int(value)
}
```

Nine digits always fit in an `Int32`, so the fast way reads them exactly; past nine it hands over
to `Int(digits)`. The tests read 1, 3, 9, 11 and 20 digits, and both of the check's mutants get
past every one:

```sh
mutastic run samples/fastpath
```

<!-- output: equivalence/fast-path-missed -->
```text
 ❯ Sources/FastPath/Digits.swift  2 missed in 1 function

  ✗ MISSED  no test checks read() at digits.utf8.count == 9 · md350bdfc
   ┌─ Sources/FastPath/Digits.swift:3
   │
 2 │ public func read(_ digits: String) -> Int? {
 3 │   if digits.utf8.count > 9 {
   │                        ^ > changed to >=
 4 │     return Int(digits)
   │
   = mutant  - if digits.utf8.count > 9 {
             + if digits.utf8.count >= 9 {
   = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary
   = also    ✗ no test needs digits.utf8.count > 9 to be false in read() · md9256de3
             + if true {
   = note: covered by FastPathTests.readsAFewDigits(), FastPathTests.readsMoreThanAnInt32Holds(), FastPathTests.readsNineDigits() and 1 more (all 4 covering tests still pass)
   = help: test read() with digits.utf8.count = 9 and assert the result

   done when  mutastic verify md350bdfc,md9256de3 samples/fastpath passes
   reproduce  mutastic run --only=md350bdfc,md9256de3 samples/fastpath
   or ignore  mutastic ignore <id> --reason="<why>" samples/fastpath for each of md350bdfc, md9256de3

 hint: mutastic next samples/fastpath   (the 2 missed mutants one at a time, the one most worth a test first)

     Files  0 clean | 1 with misses
   Mutants  ✓ 7 caught · ✗ 2 missed (9)
  Worst at  read() 2 ✗
     Build  one build of every mutant, 1 round (build)
 Test runs  24 (36 without coverage selection)
  Start at  04:08:31
  Duration  14.0s (setup 499ms, build 12.8s, coverage 64ms, mutants 489ms, checking 67ms, reports 0ms)
     Tests  4 on swift 6.3.3 · 4 workers
     Score  77.8%   FAIL  Below the threshold of 80: 2 missed, 0 not covered.
```

mutastic doesn't skip these on its own: a wrong guess would hide a real bug, if the fast way were
wrong at 9 digits. If the two ways really do agree there, record it as equivalent, saying why:

```sh
mutastic ignore md350bdfc --as=equivalent --reason="Differs only when \
the fast way and the safe way read 9 digits differently. That can't \
happen because any 9 digits fit in an Int32, so both read them \
exactly." samples/fastpath
```

<!-- output: equivalence/fast-path-ignore -->
```text
mutastic: md350bdfc is ignored: Differs only when the fast way and the safe way read 9 digits differently. That can't happen because any 9 digits fit in an Int32, so both read them exactly.
  recorded in samples/fastpath/.mutastic/ignores.yaml: commit it, as a decision to review
  to undo: mutastic ignore --remove md350bdfc samples/fastpath
```

It goes in `.mutastic/ignores.yaml` in the package's directory, with the line it's on and the
reason, to commit and review. It holds until that line changes, then the mutant runs again.
