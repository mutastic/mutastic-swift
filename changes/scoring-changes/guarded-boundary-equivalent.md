- **A comparison inside a guard that its sides differ is skipped as equivalent,** as the Java and
  Rust editions skip it. After `guard distance != 0 else { return i }`, `distance > 0` made
  `distance >= 0` differs only when `distance` is 0, which the guard rules out, so it's skipped with
  its reason (`equivalent: differs only when distance is 0. That can't happen because the guard
  distance != 0 before it rules it out.`), and so is any other change to that comparison that
  differs only when its sides are equal. The guard can be the `if` or `guard` around or before it,
  the `else` of an `if a == b`, an `if a == b` before it that leaves, an earlier condition of the
  same `if`, or the left of an `&&` or `||`. Each side must be an integer literal, or a whole number
  that can't change: a parameter or a `let` with its integer type written, bound once, or a `let`
  stored property. On the corpus it skips 13 mutants in swift-algorithms, 9 in swift-collections
  and 2 in swift-protobuf, none of them caught before.
