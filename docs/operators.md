# Operators

An operator is a kind of change; each mutant is one operator applied at one place. The Swift edition uses the other editions' ids wherever the meaning is the same, so a rule, a script or an agent that names `mutastic/boundary` means one thing in all three, and adds three of Swift's own, under `swift/`.

A run uses `defaults` unless `--operators` says otherwise: `--operators=stronger` adds the `stronger` set to the defaults, `--operators=extended` or `all` adds Swift's own too, and a list of ids separated by commas picks exactly those. Each card links to its operator's section here.

- [Conditions](operators/conditions.md): comparisons, conditions, and how two combine.
- [Arithmetic](operators/arithmetic.md): operators, signs and bits.
- [Returns and errors](operators/returns.md): what a function returns, and what a `try` does.
- [Calls and writes](operators/calls.md): calls, assignments and writes left out.
- [Arguments](operators/arguments.md): what a call is given.
- [Library methods](operators/library.md): the standard library's methods swapped for their counterparts.
- [Iterators](operators/iterators.md): a chain's matches and stages, where the Java edition has streams.
- [Optionals](operators/options.md): `??` and optional chains, where the Java edition has `Optional`.

## Every operator

| Operator | Set | Page |
|---|---|---|
| [`mutastic/boundary`](operators/conditions.md#boundary) | defaults | Conditions |
| [`mutastic/remove-conditional`](operators/conditions.md#remove-conditional) | defaults | Conditions |
| [`mutastic/logical-connector`](operators/conditions.md#logical-connector) | defaults | Conditions |
| [`mutastic/comparison`](operators/conditions.md#comparison) | stronger | Conditions |
| [`mutastic/other-comparison`](operators/conditions.md#other-comparison) | stronger | Conditions |
| [`swift/remove-guard`](operators/conditions.md#remove-guard) | extended | Conditions |
| [`mutastic/math`](operators/arithmetic.md#math) | defaults | Arithmetic |
| [`mutastic/other-arithmetic`](operators/arithmetic.md#other-arithmetic) | stronger | Arithmetic |
| [`mutastic/remove-negation`](operators/arithmetic.md#remove-negation) | stronger | Arithmetic |
| [`mutastic/bitwise`](operators/arithmetic.md#bitwise) | stronger | Arithmetic |
| [`mutastic/return-value`](operators/returns.md#return-value) | defaults | Returns and errors |
| [`mutastic/unwrap-try`](operators/returns.md#unwrap-try) | defaults | Returns and errors |
| [`swift/try-nil`](operators/returns.md#try-nil) | extended | Returns and errors |
| [`mutastic/remove-void-call`](operators/calls.md#remove-void-call) | defaults | Calls and writes |
| [`mutastic/remove-discarded-call`](operators/calls.md#remove-discarded-call) | defaults | Calls and writes |
| [`mutastic/remove-assignment`](operators/calls.md#remove-assignment) | defaults | Calls and writes |
| [`mutastic/remove-field-write`](operators/calls.md#remove-field-write) | stronger | Calls and writes |
| [`mutastic/boolean-constant`](operators/arguments.md#boolean-constant) | stronger | Arguments |
| [`library/swap-string`](operators/library.md#swap-string) | defaults | Library methods |
| [`library/swap-math`](operators/library.md#swap-math) | defaults | Library methods |
| [`library/swap-ends`](operators/library.md#swap-ends) | stronger | Library methods |
| [`library/swap-index-of`](operators/library.md#swap-index-of) | stronger | Library methods |
| [`stream/swap-match`](operators/iterators.md#swap-match) | defaults | Iterators |
| [`stream/remove-stage`](operators/iterators.md#remove-stage) | defaults | Iterators |
| [`optional/no-default`](operators/options.md#no-default) | stronger | Optionals |
| [`optional/always-default`](operators/options.md#always-default) | stronger | Optionals |
| [`swift/chain-nil`](operators/options.md#chain-nil) | extended | Optionals |
