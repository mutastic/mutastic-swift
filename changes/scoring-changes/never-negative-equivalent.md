- **A comparison of an unsigned value with 0 is skipped as equivalent where it can't differ,** as
  the Java and Rust editions skip it. `n == 0` made `n <= 0`, `n > 0` made `n != 0` and `n >= 0`
  made always true differ only when `n` is below 0, which a `UInt` never is, so each is skipped with
  its reason (``equivalent: differs only when n is below 0. That can't happen because `n` is a
  `UInt`.``). The value must be one the source proves unsigned: a type written `UInt` or `UInt8` to
  `UInt64` (a parameter, a binding or a stored property), a value made one, `UInt(x)`, or arithmetic
  on those. A collection's `count` isn't proved: a type of the project's own can give it as it
  likes. On the corpus it skips 15 mutants in swift-collections, 5 in swift-subprocess, 4 in
  swift-nio, 2 each in swift-argument-parser and swift-protobuf, and 1 in swift-service-lifecycle,
  none of them caught before.
