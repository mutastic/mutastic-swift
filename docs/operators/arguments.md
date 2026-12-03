# Arguments

Operators that change what a call is given.

| Operator | Changes | Set |
|---|---|---|
| [`mutastic/boolean-constant`](#boolean-constant) | a `true` or `false` passed to a call, turned over | stronger |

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

`mutastic/boolean-constant`, in `stronger`. A `true` passed to a call becomes `false`, and `false` becomes `true`. It asks whether a test notices what the flag changes.

## Next

- [Every operator](../operators.md), in one table.
