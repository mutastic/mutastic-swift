# Arguments

Operators that change what a call is given.

| Operator | Changes | Set |
|---|---|---|
| [`mutastic/boolean-constant`](#boolean-constant) | a `true` or `false` passed to a call, or set as a default argument, a stored property's or a global's value, turned over | stronger |

The mutants each makes, on `samples/operators/Sources/Operators/Arguments.swift`:

```sh
mutastic mutants samples/operators \
  --at=Sources/Operators/Arguments.swift:1-99 \
  --operators=mutastic/boolean-constant
```

<!-- output: operators/arguments -->
```text
m68445228 Sources/Operators/Arguments.swift:8:33 mutastic/boolean-constant true becomes false in customerReceipt
no estimate: no run is recorded here yet; run once to get estimates, or add --estimate
1 mutant
```

## Boolean constant

`mutastic/boolean-constant`, in `stronger`. A `true` passed to a call becomes `false`, and `false` becomes `true`; so does one that is the whole of a default argument, `bold: Bool = true`, or of a stored property's or a global's value, `let express = true`. It asks whether a test notices what the flag changes.

**The test that catches it:** one that asserts what the flag changes: here, a customer's receipt of two items, joined by `, priced `. A receipt of one item has nothing to join, so it reads the same either way.

## Next

- [Every operator](../operators.md), in one table.
