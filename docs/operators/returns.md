# Returns and errors

Operators that change what a function gives back, or what happens when the code it calls throws.

| Operator | Changes | Set |
|---|---|---|
| [`mutastic/return-value`](#return-value) | a returned value to a plain one | defaults |
| [`mutastic/unwrap-try`](#unwrap-try) | `try` to `try!` | defaults |
| [`swift/try-nil`](#try-nil) | `try?` to `nil` | extended |

The mutants each makes, on `samples/operators/Sources/Operators/Returns.swift`:

```sh
mutastic mutants samples/operators \
  --at=Sources/Operators/Returns.swift:1-99 \
  --operators=mutastic/return-value,mutastic/unwrap-try,swift/try-nil
```

<!-- output: operators/returns -->
```text
m744350a0 Sources/Operators/Returns.swift:9:10 mutastic/return-value returns 0 instead in quantity
m9f1b2d06 Sources/Operators/Returns.swift:14:14 mutastic/unwrap-try try becomes try! in doubled
mec14e21a Sources/Operators/Returns.swift:15:10 mutastic/return-value returns 0 instead in doubled
m7af31f52 Sources/Operators/Returns.swift:20:15 swift/try-nil try? quantity(text) becomes nil in maybeQuantity
m19078168 Sources/Operators/Returns.swift:21:10 mutastic/return-value returns nil instead in maybeQuantity
no estimate: no run is recorded here yet; run once to get estimates, or add --estimate
5 mutants
```

## Return value

`mutastic/return-value`, in the defaults. A returned value is replaced by a plain one of its type: `0`, or `1` where the code returns `0`; `true` or `false`; `""`; `nil` for an optional. It asks whether any test looks at what the function returns.

**The test that catches it:** one that asserts a result other than the plain value: here, `quantity("3")` is 3, not 0. A quantity of 0 wouldn't tell them apart.

## Unwrap try

`mutastic/unwrap-try`, in the defaults. A `try` becomes `try!`, so an error thrown there crashes instead of reaching the code that handles it. It asks for a test where the call throws.

**The test that catches it:** one where the call throws, asserting the error comes back: here, `doubled("lots")` throws `BadQuantity`, where the mutant crashes.

## Try nil

`swift/try-nil`, Swift's own, in `extended` and `all`, not in the defaults or `stronger`. A `try?` whose value is used gives `nil`, as if what it tried had thrown. It asks for a test where the call works, and one where it doesn't.

**The test that catches it:** one where the call works, asserting its value: here, `maybeQuantity("3")` is 3, where the mutant gives `nil`.

## Next

- [Every operator](../operators.md), in one table.
