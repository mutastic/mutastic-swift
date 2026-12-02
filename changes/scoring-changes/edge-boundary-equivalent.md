- **A boundary where both sides give the same value at the edge is skipped as equivalent,** as the
  Java and Rust editions skip it. In `if x > largest { largest = x }`, `>` made `>=` stores, at
  `x == largest`, the value already there, and in `a < b ? a : b` either side is the same there, so
  the mutant is skipped (`equivalent: both sides give the same value at the edge`). The comparison
  must be the whole condition of an `if` or a `?:`, deciding one thing: an assignment of one side to
  the other, or one side in each branch. Each side must be an integer literal or a whole number of
  a type the source writes, and the side stored to a local, a parameter or a stored property no
  observer, wrapper or subclass sees written. Swift code mostly calls `min` and `max` for this: on
  the corpus it skips none.
