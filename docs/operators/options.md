# Optionals

Operators that change how an optional is unwrapped: its default, or a chain through it. Where the Java edition has `Optional`, Swift has these.

| Operator | Changes | Set |
|---|---|---|
| [`optional/no-default`](#no-default) | `a ?? b` to `a!` | stronger |
| [`optional/always-default`](#always-default) | `a ?? b` to the default alone | stronger |
| [`swift/chain-nil`](#chain-nil) | an optional chain to `nil` | extended |

The mutants each makes, on `samples/operators/Sources/Operators/Options.swift`:

```sh
mutastic mutants samples/operators \
  --at=Sources/Operators/Options.swift:1-99 \
  --operators=optional/no-default,optional/always-default,swift/chain-nil
```

<!-- output: operators/options -->
```text
m6bf25672 Sources/Operators/Options.swift:23:21 optional/always-default customer.nickname ?? "friend" becomes nil ?? "friend" in displayName
m09d157d2 Sources/Operators/Options.swift:23:21 optional/no-default customer.nickname ?? "friend" becomes customer.nickname! in displayName
m8933c593 Sources/Operators/Options.swift:28:14 swift/chain-nil customer?.address?.city becomes nil in city
m343ad6e8 Sources/Operators/Options.swift:29:15 optional/always-default city ?? "unknown" becomes nil ?? "unknown" in city
m508dfb59 Sources/Operators/Options.swift:29:15 optional/no-default city ?? "unknown" becomes city! in city
no estimate: no run is recorded here yet; run once to get estimates, or add --estimate
5 mutants
```

## No default

`optional/no-default`, in `stronger`. The default is taken away, so a `nil` crashes instead. It asks for a test where the value is `nil`.

**The test that catches it:** one where the value is `nil`: here, a customer who gave no nickname is shown as `friend`, where the mutant crashes.

## Always default

`optional/always-default`, in `stronger`. The value is taken as `nil`, so the default is always used. It asks for a test where the value is there.

**The test that catches it:** one where the value is there: here, a customer whose nickname is `Al` is shown as `Al`, not `friend`.

## Chain nil

`swift/chain-nil`, Swift's own, in `extended` and `all`, not in the defaults or `stronger`. An optional chain whose value is used, `customer?.address?.city`, gives `nil`, as if a link in it were missing.

**The test that catches it:** one where every link of the chain is there: here, a customer with an address in Leeds lives in `Leeds`, not `unknown`.

## Next

- [Every operator](../operators.md), in one table.
