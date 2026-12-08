# Arid rules

A mutant your tests miss asks for a test. Some ask for one nobody should write: a changed log line,
the room an array starts with. mutastic skips those on its own, as arid, and each skip names its
rule. This page has a section for each rule the Swift edition has: what it skips, why, when to
bring it back, and the setting that does.

A skipped mutant is still made and keeps its id. It isn't in the score, and the summary counts it
(`3 skipped (3 arid)`). To see what the rules hide in your code, run the mutants they skip with
`MUTASTIC_ARID=audit`: the summary gains an `Arid audit` row saying how many ran and what they did.

```sh
MUTASTIC_ARID=audit mutastic run samples/arid --operators=all
```

<!-- output: arid/audit -->
```text
    Mutants  ✓ 13 caught · ✗ 6 missed · 20 skipped (20 arid) (39)
 Arid audit  20 ran anyway: 4 caught (0 by an assertion), 16 missed, 0 not covered
```

Of the 20 mutants the rules skip here, the 4 caught are the C results rule's: each makes the check
of `pthread_mutex_init`'s result fail, and the code calls `fatalError`, a crash rather than a
test's check, which says nothing either way. A catch counts as by an assertion when the failing
test's failure is a failed `#expect` or `#require`, an `Issue.record`, or an XCTest assertion.

To bring a rule back, cover the code that needs it with a `mutate:` rule in `mutastic.yaml`, naming
the rule in `arid:`, as each section shows. Without `arid:`, a `mutate:` rule brings back every
arid skip in the code it covers, whichever rule made it. `mutastic explain` on a skipped mutant
gives the rule and the setting, ready to copy.

Each example below is from `samples/arid`, a package with a type for each rule and a test of it.

## Output

`mutastic:output`

A call that only writes output, and the code in its arguments: `print`, `dump`, `NSLog`,
`os_log`, or a logger's log method. A call of the project's own function whose body only writes
output is skipped too, and so is the code in its arguments.

<!-- from: samples/arid/Sources/Arid/Orders.swift -->
```swift
  public func save(_ id: Int) -> Int {
    print("saved order \(id + 1)")
    return id
  }
```

**Why:** a test that reads what was printed pins words that change for people, not for the code.
The call itself is skipped too: removing it changes only what's written.

**When to bring it back:** the output is what other code reads, such as an audit trail a tool
parses.

```yaml
rules:
  - mutate: Orders.save
    arid: [mutastic:output]
    reason: the audit tool reads these lines
```

**Check it:** what `mutastic explain` says of the skipped mutant:

<!-- output: arid/output -->
```

  SKIPPED  arid: only writes output
   ┌─ Sources/Arid/Orders.swift:6
   │
 5 │   public func save(_ id: Int) -> Int {
 6 │     print("saved order \(id + 1)")
   │                             ^ + changed to -
 7 │     return id
   │
   = mutant  - print("saved order \(id + 1)")
             + print("saved order \(id - 1)")
   = operator  mutastic/math · https://docs.mutastic.io/swift/operators/arithmetic/#math

   reproduce  mutastic run --only=me02145d8 samples/arid

 About this mutant ───────────────────────────────────────────────
    = change    print("saved order \(id + 1)") → print("saved order \(id - 1)")
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/math: `+` becomes `-`, `*` becomes `/`, `&+` becomes `&-`, `+=` becomes
                `-=`, and the other way round.
    = arid      mutastic:output: A call that only writes output, and the code in its arguments:
                `print`, `dump`, `NSLog`, `os_log`, or a logger's log method.
                docs: https://docs.mutastic.io/reference/arid/#output
                to run it, add to mutastic.yaml:
                  rules:
                    - mutate: Orders.save
                      arid: [mutastic:output]
                      reason: <why a test should check it>
    = id        me02145d8: `m` and the first 8 hex digits of its fingerprint, e02145d8b31d66a7, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `print("saved order \(id + 1)")` in Orders.save, line 6, column 29: the function's
                site 1, counting from 1 in source order
    = last run  none yet: `run` or `next` records one
```

## Messages

`mutastic:messages`

The message of `assert`, `precondition`, `assertionFailure`, `preconditionFailure` or `fatalError`,
which only a failed check reads.

<!-- from: samples/arid/Sources/Arid/Totals.swift -->
```swift
    precondition(sum >= 0, "a total of \(sum - 1)")
```

**Why:** the message is only read when the check fails and the program stops. The check itself
counts: its condition's mutants run.

**When to bring it back:** the message is shown to someone who acts on it, and you test it.

```yaml
rules:
  - mutate: Totals.total
    arid: [mutastic:messages]
    reason: support reads the message in crash reports
```

**Check it:**

<!-- output: arid/messages -->
```

  SKIPPED  arid: only a failed check's message
   ┌─ Sources/Arid/Totals.swift:7
   │
 6 │     let sum = amounts.reduce(0, +)
 7 │     precondition(sum >= 0, "a total of \(sum - 1)")
   │                                              ^ - changed to +
 8 │     return sum
   │
   = mutant  - precondition(sum >= 0, "a total of \(sum - 1)")
             + precondition(sum >= 0, "a total of \(sum + 1)")
   = operator  mutastic/math · https://docs.mutastic.io/swift/operators/arithmetic/#math

   reproduce  mutastic run --only=mf2d21a62 samples/arid

 About this mutant ───────────────────────────────────────────────
    = change    precondition(sum >= 0, "a total of \(sum - 1)") → precondition(sum >= 0, "a total of
                \(sum + 1)")
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/math: `+` becomes `-`, `*` becomes `/`, `&+` becomes `&-`, `+=` becomes
                `-=`, and the other way round.
    = arid      mutastic:messages: The message of `assert`, `precondition`, `assertionFailure`,
                `preconditionFailure` or `fatalError`, which only a failed check reads.
                docs: https://docs.mutastic.io/reference/arid/#messages
                to run it, add to mutastic.yaml:
                  rules:
                    - mutate: Totals.total
                      arid: [mutastic:messages]
                      reason: <why a test should check it>
    = id        mf2d21a62: `m` and the first 8 hex digits of its fingerprint, f2d21a628e25e5d5, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `precondition(sum >= 0, "a total of \(sum - 1)")` in Totals.total, line 7, column
                46: the function's site 1, counting from 1 in source order
    = last run  none yet: `run` or `next` records one
```

## Capacity

`mutastic:capacity`

The room a collection or a buffer starts with or makes, and the arithmetic that works it out:
`reserveCapacity(_:)`'s argument, a `minimumCapacity:` or `Data(capacity:)`'s.

<!-- from: samples/arid/Sources/Arid/Names.swift -->
```swift
    out.reserveCapacity(names.count * 2)
```

**Why:** a collection grows when it needs to, so the room it starts with changes how fast the code
is, not what it gives back. Removing the call itself still counts.

**When to bring it back:** the size is part of what the code promises, such as a buffer handed to C
that must be big enough.

```yaml
rules:
  - mutate: Names.doubled
    arid: [mutastic:capacity]
    reason: the buffer goes to a C call that fills it
```

**Check it:**

<!-- output: arid/capacity -->
```

  SKIPPED  arid: only sizes a collection's first allocation
   ┌─ Sources/Arid/Names.swift:7
   │
 6 │     var out: [String] = []
 7 │     out.reserveCapacity(names.count * 2)
   │                                     ^ * changed to /
 8 │     for name in names {
   │
   = mutant  - out.reserveCapacity(names.count * 2)
             + out.reserveCapacity(names.count / 2)
   = operator  mutastic/math · https://docs.mutastic.io/swift/operators/arithmetic/#math

   reproduce  mutastic run --only=m705900ae samples/arid

 About this mutant ───────────────────────────────────────────────
    = change    out.reserveCapacity(names.count * 2) → out.reserveCapacity(names.count / 2)
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/math: `+` becomes `-`, `*` becomes `/`, `&+` becomes `&-`, `+=` becomes
                `-=`, and the other way round.
    = arid      mutastic:capacity: The room a collection or a buffer starts with or makes, and the
                arithmetic that works it out: `reserveCapacity(_:)`'s argument, a `minimumCapacity:`
                or `Data(capacity:)`'s. Removing the call itself is counted.
                docs: https://docs.mutastic.io/reference/arid/#capacity
                to run it, add to mutastic.yaml:
                  rules:
                    - mutate: Names.doubled
                      arid: [mutastic:capacity]
                      reason: <why a test should check it>
    = id        m705900ae: `m` and the first 8 hex digits of its fingerprint, 705900aec0f983d0, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `out.reserveCapacity(names.count * 2)` in Names.doubled, line 7, column 37: the
                function's site 1, counting from 1 in source order
    = last run  none yet: `run` or `next` records one
```

## C results

`mutastic:c-results`

A `precondition`, an `assert` or a `guard` that fails, of a C call's result against a constant
(`err == 0` after `pthread_mutex_init`), and the check itself.

<!-- from: samples/arid/Sources/Arid/Counter.swift -->
```swift
    guard pthread_mutex_init(lock, nil) == 0 else { fatalError("lock failed") }
```

**Why:** no test can make the C library fail there, so no test can tell the check from one that's
never true.

**When to bring it back:** your tests can make the call fail, through a C function of your own.

```yaml
rules:
  - mutate: Counter.init
    arid: [mutastic:c-results]
    reason: the tests swap in a C stub that fails
```

**Check it:**

<!-- output: arid/c-results -->
```

  SKIPPED  arid: only checks a C call's result
    ┌─ Sources/Arid/Counter.swift:13
    │
 12 │   public init() {
 13 │     guard pthread_mutex_init(lock, nil) == 0 else { fatalError("lock failed") }
    │           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ now always false
 14 │   }
    │
    = mutant  - guard pthread_mutex_init(lock, nil) == 0 else { fatalError("lock failed") }
              + guard false else { fatalError("lock failed") }
    = operator  mutastic/remove-conditional · https://docs.mutastic.io/swift/operators/conditions/#remove-conditional

    reproduce  mutastic run --only=m9019ac5e samples/arid

 About this mutant ───────────────────────────────────────────────
    = change    pthread_mutex_init(lock, nil) == 0 → false
                the code the switch puts in place of the original when this mutant is live
    = operator  mutastic/remove-conditional: A condition is made always `true`, and in another
                mutant always `false`, so both sides of the decision have to matter to a test. An
                `if let` or a `guard let` is made never to bind, as if the value were `nil`.
    = arid      mutastic:c-results: A `precondition`, an `assert` or a `guard` that fails, of a C
                call's result against a constant (`err == 0` after `pthread_mutex_init`), and the
                check itself: no test can make the C library fail.
                docs: https://docs.mutastic.io/reference/arid/#c-results
                to run it, add to mutastic.yaml:
                  rules:
                    - mutate: Counter.init
                      arid: [mutastic:c-results]
                      reason: <why a test should check it>
    = id        m9019ac5e: `m` and the first 8 hex digits of its fingerprint, 9019ac5e5a340915, a
                SHA-256 of the file, function, operator, site and change
                no line number goes in, so the id stays the same when code above it moves
    = site      `pthread_mutex_init(lock, nil) == 0` in Counter.init, line 13, column 11: the
                function's site 2, counting from 1 in source order
    = last run  none yet: `run` or `next` records one
```

## What the Swift edition doesn't skip

The other editions have more rules, for code Swift doesn't have or that the Swift edition makes no
mutant of yet: trivial accessors, debug representations, waits, thread settings and others. Every
mutant the Swift edition makes outside the four rules above counts.
