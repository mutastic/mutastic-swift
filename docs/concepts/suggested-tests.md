# Suggested tests

A missed mutant asks for a test, and the hard part is often the input: which value would tell the
code from its mutant. Each missed mutant shows the whole numbers its covering tests passed to its
function (`inputs seen: 2, 10`), so what they never tried is plain. For many, mutastic also writes
the test that would catch it, found by running your code. Here `fee()` is checked at 2 and 10 days,
never at 7:

```sh
mutastic explain m0fd22c1b samples/suggestions
```

<!-- output: concepts/suggested-test -->
```text

  ✗ MISSED  no test checks fee() at days == 7
    ┌─ Sources/Suggestions/Rates.swift:10
    │
  9 │   public func fee(days: Int) -> Int {
 10 │     if days > 7 {
    │             ^ > changed to >=
 11 │       return base * 2
    │
    = mutant  - if days > 7 {
              + if days >= 7 {
    = operator  mutastic/boundary · https://docs.mutastic.io/swift/operators/conditions/#boundary
    = note: every test calls fee() away from the boundary
            inputs seen: 2, 10 (none is 7)
            covered by SuggestionsTests.longHiresPayDouble() (its 1 covering test still passes)
    = help: test fee() with days = 7 and assert the result

            // in Tests/SuggestionsTests/RatesTests.swift
            @Test func feeWithDays7ForBase7() {
              #expect(Rates(base: 7).fee(days: 7) == 7) // today 7 · with this mutant 14
            }
            check today's value is the one you intend: the test pins what the code does now

    done when  mutastic verify m0fd22c1b samples/suggestions passes
    reproduce  mutastic run --only=m0fd22c1b samples/suggestions
    or ignore  mutastic ignore m0fd22c1b --reason="<why>" samples/suggestions

 About this mutant ───────────────────────────────────────────────
    = change    days > 7 → days >= 7
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/boundary: `<` becomes `<=`, `>=` becomes `>`, and the other way round. It
                finds the off-by-one at the edge of a rule, free delivery from 50 say, which tests
                that only try values far from the edge never notice.
    = id        m0fd22c1b: `m` and the first 8 hex digits of its fingerprint, 0fd22c1b67a48408, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `days > 7` in Rates.fee, line 10, column 13: the function's site 1, counting from 1
                in source order
    = last run  none yet: `run` or `next` records one
```

## How it's found

mutastic calls the function with candidate inputs, first as it is and then with the mutant in, and
keeps the first input where the two give different results. The constants on the mutant's line,
and one either side of each, come first, then the values the tests passed, then a few small
numbers. The value the test asserts is what the call gives today, and the comment says what it gave
with the mutant. Neither is guessed: both come from running the code.

A function that answers the same call two ways, because it reads the clock, a random number or
state another call changed, gets no suggestion: each call is made twice, and any difference means
none. The test pins what the code does today: check that's what it should do before you keep it.
When today's value is wrong, the test is still the one to write, with the value it should be.

The calls run outside your tests, in a probe: a test mutastic writes into each test target of its
copy of your package, beside your tests, which a run of your tests never lists. A SwiftPM package's
probe runs through its test binary, and an Xcode project's through `xcodebuild
test-without-building`, for at most 5 seconds. `--no-suggestions` turns the search off, so nothing
of yours runs outside your tests.

## Which get one

A suggestion is written only where mutastic can make the call a test would make:

- **The call:** a function at the top level, a `static` or `class` function, or a method, whose
  parameters are all whole numbers (`Int`, `UInt8`, `Int64` and the rest), and which a test can
  reach with `@testable import`: not `private` or `fileprivate`, nor in a type that is, nor inside
  another function.
- **The value it's called on,** for a method: made by one of its type's initializers whose
  parameters without a default are all whole numbers, or have none.
- **The result:** a whole number or a `Bool`, which a test compares with a literal. A function that
  throws is called with `try`; an `async` one gets none.

## Where it goes

The test is a Swift Testing test, `@Test func` with `#expect`, for the first file by name of the
first test target that tests the function's module, and the card says which: `// in
Tests/SuggestionsTests/RatesTests.swift`. A number is added to its name if the file already has a
function by that name.

The name says where the input sits, not its value, which goes stale when the spec moves: the number
stays in the call. For a call of one argument, a zero or a negative input says so,
`feeWhenDaysIsZero`; otherwise, at the edge of the literal the condition compares it with, or one
either side, by the parameter's name: `discountAtTheTotalEdge` for 100 in `total >= 100`,
`discountJustBelowTheTotalEdge` for 99. Anything else is named for its arguments, as is a call of
more than one, and a method's, whose value is made with numbers too: `feeWithDays7ForBase7` above.

`--format=agent` gives the same test under `test to add in`.

## A function no test reaches

A function no test reaches at all gets a starting point instead: under *Not covered*, `try:` and
an assertion to start its first test with (`start with:` in `--format=agent`, one for each call
found, up to ten), found the same way, so the test it starts catches one of the function's mutants.
Here no test calls anything in `Postage.swift`:

<!-- from: samples/suggestions/Sources/Suggestions/Postage.swift -->
```swift
/// What a parcel costs to send, by its weight in kilos.
public func postage(kilos: Int) -> Int {
  if kilos > 5 {
    return zone(kilos) * 4
  }
  return 4
}

func zone(_ kilos: Int) -> Int {
  kilos > 20 ? 3 : 2
}

/// The label printed on a parcel.
public func label(_ name: String) -> String {
  name.isEmpty ? "unnamed" : name
}
```

```sh
mutastic run samples/suggestions
```

<!-- output: concepts/starting-point -->
```text
 Not covered (no test reaches these lines)
   ○ Sources/Suggestions/Postage.swift:3-6 postage() (6 mutants)
   ○ Sources/Suggestions/Postage.swift:10 zone() (4 mutants)
   ○ Sources/Suggestions/Postage.swift:15 label() (1 mutant)
     try: #expect(postage(kilos: 6) == 8)
```

`zone()` and `label()` get none. `zone()` isn't public, so only the package's own code gives it
inputs, and a test of it alone might test what can't happen; `label()` takes text, which mutastic
doesn't make up. And where no input tried reaches the line, or none tells the code from its mutant,
there's nothing to say: no assertion is better than one that's guessed.

In `--format=jsonl`, the mutant's event has the suggested test as `suggestedTest`: where it goes,
its name, its code, the call, and both values.
