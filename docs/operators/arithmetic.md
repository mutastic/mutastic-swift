# Arithmetic

Operators that change a calculation: its operator, a sign, or the bits it combines. They ask whether a test checks the number a calculation gives, not only that it gives one.

| Operator | Changes | Set |
|---|---|---|
| [`mutastic/math`](#math) | `+` and `-`, `*` and `/`, `&+` and `&-`, and their compound forms | defaults |
| [`mutastic/other-arithmetic`](#other-arithmetic) | each of `+ - * / %` to the others | stronger |
| [`mutastic/remove-negation`](#remove-negation) | `-x` to `x` | stronger |
| [`mutastic/bitwise`](#bitwise) | `&`, `\|` and `^` to the other two | stronger |

The mutants each makes, on `samples/operators/Sources/Operators/Arithmetic.swift`:

```sh
mutastic mutants samples/operators \
  --at=Sources/Operators/Arithmetic.swift:1-99 \
  --operators=mutastic/math,mutastic/other-arithmetic,mutastic/remove-negation \
  --operators=mutastic/bitwise
```

<!-- output: operators/arithmetic -->
```text
m546da426 Sources/Operators/Arithmetic.swift:3:9 mutastic/other-arithmetic price * quantity becomes price % quantity in lineTotal
m73992666 Sources/Operators/Arithmetic.swift:3:9 mutastic/other-arithmetic price * quantity becomes price + quantity in lineTotal
m6f1bd46c Sources/Operators/Arithmetic.swift:3:9 mutastic/other-arithmetic price * quantity becomes price - quantity in lineTotal
m8d1a47d8 Sources/Operators/Arithmetic.swift:3:9 mutastic/math * becomes / in lineTotal
m4a608996 Sources/Operators/Arithmetic.swift:8:3 mutastic/remove-negation -amount becomes amount in refund
m1c0ebdba Sources/Operators/Arithmetic.swift:13:9 mutastic/bitwise flags & flag becomes (flags ^ flag) in hasFlag
m272c1d6b Sources/Operators/Arithmetic.swift:13:9 mutastic/bitwise flags & flag becomes (flags | flag) in hasFlag
no estimate: no run is recorded here yet; run once to get estimates, or add --estimate
7 mutants
```

## Math

`mutastic/math`, in the defaults. `+` becomes `-`, `*` becomes `/`, `&+` becomes `&-`, `+=` becomes `-=`, and the other way round.

## Other arithmetic

`mutastic/other-arithmetic`, in `stronger`. Each of `+`, `-`, `*`, `/` and `%` becomes each of the others that `mutastic/math` doesn't make, and the same for their compound forms; `%` isn't made on a floating-point value, which has none.

## Remove negation

`mutastic/remove-negation`, in `stronger`. A minus in front of a value is taken away.

## Bitwise

`mutastic/bitwise`, in `stronger`. Each of `&`, `|` and `^` becomes each of the other two.

## Next

- [Every operator](../operators.md), in one table.
